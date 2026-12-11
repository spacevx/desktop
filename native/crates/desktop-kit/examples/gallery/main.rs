mod collections;
mod forms;
mod navigation;
mod overlays;
mod section;

use desktop_kit::{
    Appearance, Assets, BannerPresence, Button, CheckboxValue, DialogHandle, DialogKind,
    FilterList, ListHandle, Select, TabBar, TabBarKind, Theme,
    tokens::{form, typography},
};
use gpui_kit::{
    AnyElement, App, AppContext, Bounds, Context, Entity, InteractiveElement, IntoElement,
    ParentElement, Pixels, Render, SharedString, StatefulInteractiveElement, Styled, TaskExt,
    Window, WindowBounds, WindowOptions,
    base::input::{InputState, TextareaState},
    div, px, relative, size,
};

const THEME_VARIABLE: &str = "DESKTOP_GALLERY_THEME";
const SCENE_VARIABLE: &str = "DESKTOP_GALLERY_SCENE";
const ACTIVATION_VARIABLE: &str = "DESKTOP_GALLERY_INACTIVE";
const INITIAL_PANEL_WIDTH: f32 = 250.0;
const PAGE_SWITCH_WIDTH: f32 = 420.0;
const SELECT_OPTIONS: [&str; 3] = ["Default merge", "Squash and merge", "Rebase"];
const WINDOW_WIDTH: f32 = 960.0;
const WINDOW_HEIGHT: f32 = 900.0;

struct Gallery {
    summary: Entity<InputState>,
    read_only: Entity<InputState>,
    description: Entity<TextareaState>,
    checkbox: CheckboxValue,
    radio: usize,
    tab: usize,
    switch: usize,
    vertical_tab: usize,
    banner: BannerPresence,
    page: usize,
    select: Entity<Select>,
    list: ListHandle,
    list_selection: Option<usize>,
    branches: Entity<FilterList>,
    panel_width: Pixels,
    dropped: Option<SharedString>,
    is_popover_open: bool,
    dialog: DialogHandle,
    dialog_kind: DialogKind,
    is_dialog_open: bool,
}

impl Gallery {
    fn new(window: &mut Window, cx: &mut Context<'_, Self>) -> Self {
        let summary = cx.new(|cx| InputState::new(window, cx).placeholder("Summary (required)"));
        let read_only = cx.new(|cx| {
            let mut state =
                InputState::new(window, cx).default_value("C:\\Users\\octocat\\desktop");
            state.set_disabled(true, cx);
            state
        });
        let description = cx.new(|cx| TextareaState::new(window, cx).placeholder("Description"));
        let select = cx.new(|cx| {
            let options = SELECT_OPTIONS.map(SharedString::new_static).to_vec();
            let mut select = Select::new(options, Some(0), window, cx);
            select.set_label("Merge method", cx);
            select
        });
        let branches = cx.new(|cx| {
            let mut list = FilterList::new("Filter", px(collections::ROW_HEIGHT), window, cx);
            list.set_groups(collections::branch_groups(), cx);
            list
        });
        Self {
            summary,
            read_only,
            description,
            checkbox: CheckboxValue::On,
            radio: 0,
            tab: 0,
            switch: 1,
            vertical_tab: 0,
            banner: BannerPresence::Shown,
            page: 0,
            select,
            list: ListHandle::new(cx),
            list_selection: Some(2),
            branches,
            panel_width: px(INITIAL_PANEL_WIDTH),
            dropped: None,
            is_popover_open: false,
            dialog: DialogHandle::new(cx),
            dialog_kind: DialogKind::Normal,
            is_dialog_open: false,
        }
    }

    fn show_dialog(&mut self, kind: DialogKind, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.dialog_kind = kind;
        self.is_dialog_open = true;
        self.dialog.focus(window, cx);
        cx.notify();
    }

    fn apply_scene(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let scene = std::env::var(SCENE_VARIABLE);
        if scene.is_ok() {
            self.page = 1;
        }
        match scene.as_deref() {
            Ok("dialog") => self.show_dialog(DialogKind::Normal, window, cx),
            Ok("warning") => self.show_dialog(DialogKind::Warning, window, cx),
            Ok("select") => self.select.update(cx, Select::open),
            Ok("popover") => self.is_popover_open = true,
            Ok(_) | Err(_) => {}
        }
    }

    fn sections(&self, cx: &Context<'_, Self>) -> Vec<AnyElement> {
        if self.page == 0 {
            vec![
                forms::buttons(cx).into_any_element(),
                forms::toggles(self, cx).into_any_element(),
                forms::text_fields(self, cx).into_any_element(),
                navigation::tab_bars(self, cx).into_any_element(),
                navigation::avatars(cx).into_any_element(),
            ]
        } else {
            vec![
                overlays::overlays(self, cx).into_any_element(),
                collections::lists(self, cx).into_any_element(),
                collections::panels(self, cx).into_any_element(),
            ]
        }
    }

    fn toolbar(&self, cx: &Context<'_, Self>) -> impl IntoElement {
        let tokens = Theme::tokens(cx);
        let handle = cx.entity().downgrade();
        let pages = TabBar::new("pages")
            .kind(TabBarKind::Switch)
            .selected_index(self.page)
            .on_tab_clicked(move |index, _window, cx| {
                handle
                    .update(cx, |gallery, cx| {
                        gallery.page = index;
                        cx.notify();
                    })
                    .ok();
            })
            .tab("Controls")
            .tab("Collections and overlays");
        div()
            .flex()
            .flex_none()
            .items_center()
            .justify_between()
            .p(tokens.spacing)
            .border_b_1()
            .border_color(tokens.box_border_color)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .w(px(PAGE_SWITCH_WIDTH))
                    .child(pages),
            )
            .child(
                Button::new("toggle-theme", "Toggle theme").on_click(|_event, _window, cx| {
                    Theme::install(Theme::appearance(cx).toggled(), cx);
                }),
            )
    }
}

impl Render for Gallery {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let tokens = Theme::tokens(cx);
        div()
            .flex()
            .flex_col()
            .size_full()
            .bg(tokens.background_color)
            .text_color(tokens.text_color)
            .font_family(typography::SANS_SERIF_FAMILY)
            .text_size(tokens.font_size)
            .line_height(relative(form::LINE_HEIGHT))
            .child(self.toolbar(cx))
            .child(navigation::banner(self, cx))
            .child(
                div()
                    .id("gallery-content")
                    .flex()
                    .flex_col()
                    .flex_1()
                    .overflow_y_scroll()
                    .p(tokens.spacing_double)
                    .gap(tokens.spacing_double)
                    .children(self.sections(cx)),
            )
            .child(overlays::dialog(self, cx))
    }
}

fn initial_appearance() -> Appearance {
    match std::env::var(THEME_VARIABLE).as_deref() {
        Ok("dark") => Appearance::Dark,
        Ok(_) | Err(_) => Appearance::Light,
    }
}

fn window_options(cx: &App) -> WindowOptions {
    let bounds = Bounds::centered(None, size(px(WINDOW_WIDTH), px(WINDOW_HEIGHT)), cx);
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        focus: std::env::var_os(ACTIVATION_VARIABLE).is_none(),
        ..WindowOptions::default()
    }
}

fn main() {
    gpui_kit::application().with_assets(Assets).run(|cx| {
        gpui_kit::init(cx);
        desktop_kit::init(cx);
        Theme::install(initial_appearance(), cx);
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        gpui_kit::open_window(window_options(cx), cx, |window, cx| {
            cx.new(|cx| {
                let mut gallery = Gallery::new(window, cx);
                gallery.apply_scene(window, cx);
                gallery
            })
        })
        .detach_and_log_err(cx);
    });
}
