use desktop_kit::{Appearance, Assets, Theme, tokens::typography};
use desktop_win::context_menu::{self, Availability, Entry, MenuOwner};
use gpui_kit::{
    AppContext, Context, Entity, InteractiveElement, IntoElement, MouseButton, MouseDownEvent,
    ParentElement, Render, Result, Role, SharedString, StatefulInteractiveElement, Styled, TaskExt,
    Window, WindowOptions,
    base::{
        InputBase,
        input::{Input, InputState},
    },
    div,
};

const MENU_LABELS: [&str; 3] = [
    "Copy file path",
    "Reveal in File Explorer",
    "Discard changes…",
];

struct Checkpoints {
    summary: Entity<InputState>,
    menu_outcome: SharedString,
}

impl Checkpoints {
    fn new(window: &mut Window, cx: &mut Context<'_, Self>) -> Self {
        let summary = cx.new(|cx| InputState::new(window, cx).placeholder("Summary (required)"));
        summary.update(cx, |summary, cx| summary.focus(window, cx));
        Self {
            summary,
            menu_outcome: SharedString::new_static("Right-click here to open a native menu"),
        }
    }

    fn open_menu(window: &Window, cx: &mut Context<'_, Self>) {
        let Ok(owner) = MenuOwner::of(window) else {
            return;
        };
        cx.spawn(async move |this, cx| -> Result<()> {
            let chosen = context_menu::show(owner, &menu_entries())?;
            this.update(cx, |this, cx| {
                this.menu_outcome = describe(chosen);
                cx.notify();
            })
        })
        .detach_and_log_err(cx);
    }
}

fn menu_entries() -> Vec<Entry> {
    let item = |label: &str, availability| Entry::Item {
        label: label.to_owned(),
        availability,
    };
    let [copy, reveal, discard] = MENU_LABELS;
    vec![
        item(copy, Availability::Enabled),
        item(reveal, Availability::Enabled),
        Entry::Separator,
        item(discard, Availability::Disabled),
    ]
}

fn describe(chosen: Option<usize>) -> SharedString {
    let label = match chosen {
        Some(0) => MENU_LABELS.first(),
        Some(1) => MENU_LABELS.get(1),
        Some(3) => MENU_LABELS.get(2),
        Some(_) | None => None,
    };
    label.map_or_else(
        || SharedString::new_static("Menu dismissed"),
        |label| SharedString::from(format!("Chosen: {label}")),
    )
}

impl Render for Checkpoints {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let tokens = Theme::tokens(cx);
        let boxed = || {
            div()
                .p(tokens.spacing)
                .border_1()
                .border_color(tokens.box_border_contrast_color)
                .rounded(tokens.border_radius)
        };

        div()
            .flex()
            .flex_col()
            .size_full()
            .gap(tokens.spacing)
            .p(tokens.spacing_double)
            .bg(tokens.background_color)
            .text_color(tokens.text_color)
            .font_family(typography::SANS_SERIF_FAMILY)
            .text_size(tokens.font_size)
            .child(
                InputBase::new("summary")
                    .accessibility_label("Commit summary")
                    .p(tokens.spacing)
                    .border_1()
                    .border_color(tokens.box_border_contrast_color)
                    .rounded(tokens.border_radius)
                    .child(Input::new(&self.summary)),
            )
            .child(
                boxed()
                    .id("commit-button")
                    .role(Role::Button)
                    .aria_label("Commit to main")
                    .bg(tokens.button_background)
                    .text_color(tokens.button_text_color)
                    .child("Commit to main"),
            )
            .child(
                boxed()
                    .id("menu-area")
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(|_, _: &MouseDownEvent, window, cx| {
                            Self::open_menu(window, cx);
                        }),
                    )
                    .child(self.menu_outcome.clone()),
            )
    }
}

fn main() {
    gpui_kit::application().with_assets(Assets).run(|cx| {
        gpui_kit::init(cx);
        desktop_kit::init(cx);
        Theme::install(Appearance::Light, cx);
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        gpui_kit::open_window(WindowOptions::default(), cx, |window, cx| {
            cx.new(|cx| Checkpoints::new(window, cx))
        })
        .detach_and_log_err(cx);
    });
}
