use std::{path::PathBuf, rc::Rc, sync::Arc};

use desktop_kit::{
    Theme, TooltipDirection, TooltipExt,
    icons::{IconSymbol, icon, octicons},
    tokens::{Tokens, diff as metrics, form, image_diff as submodule_metrics},
};
use desktop_models::CommitSha;
use desktop_state::{
    AppState, Popup, ShaRole, SubmoduleDiffModel, SubmoduleItem, SubmoduleItemIcon, SubmoduleSpan,
};
use gpui_kit::{
    AnyElement, App, AppContext, ClipboardItem, Context, Entity, FontWeight, InteractiveElement,
    IntoElement, ParentElement, Render, Rgba, Role, SharedString, StatefulInteractiveElement,
    Styled, Task, Window, div, relative,
};

use super::{
    inline::{Inline, InlineBuilder, item},
    suggested_action::{ActionEmphasis, ActionText, SuggestedAction},
};

const TITLE: &str = "Submodule changes";
const COPIED: &str = "Copied!";
const OPEN_TITLE: &str = "Open this submodule on GitHub Desktop";
const OPEN_DESCRIPTION: &str = "You can open this submodule on GitHub Desktop as a normal repository to manage and commit any changes in it.";
const OPEN_BUTTON: &str = "Open repository";

pub(crate) struct SubmoduleView {
    model: Arc<SubmoduleDiffModel>,
    copied: Option<ShaRole>,
    copied_task: Option<Task<()>>,
}

const fn item_icon(kind: SubmoduleItemIcon, tokens: &Tokens) -> (IconSymbol, Rgba) {
    match kind {
        SubmoduleItemIcon::Info => (octicons::INFO, tokens.dialog_information_color),
        SubmoduleItemIcon::Modified => (octicons::DIFF_MODIFIED, tokens.color_modified),
        SubmoduleItemIcon::Added => (octicons::DIFF_ADDED, tokens.color_new),
        SubmoduleItemIcon::Removed => (octicons::DIFF_REMOVED, tokens.text_color),
        SubmoduleItemIcon::Untracked => (octicons::FILE_DIFF, tokens.color_deleted),
    }
}

fn open_or_add(path: PathBuf, cx: &mut App) {
    AppState::global(cx).update(cx, |state, cx| {
        let existing = state
            .repositories()
            .iter()
            .find(|repository| repository.path.as_path() == path.as_path())
            .map(|repository| repository.id);
        match existing {
            Some(id) => state.select_repository(id, cx),
            None => state.show_popup(Popup::AddExistingRepository { path: Some(path) }, cx),
        }
    });
}

fn open_action_text() -> ActionText {
    ActionText {
        title: OPEN_TITLE.into(),
        description: Some(InlineBuilder::default().text(OPEN_DESCRIPTION).build()),
        discoverability: Rc::from([]),
        button: OPEN_BUTTON.into(),
    }
}

impl SubmoduleView {
    pub(crate) const fn new(model: Arc<SubmoduleDiffModel>) -> Self {
        Self {
            model,
            copied: None,
            copied_task: None,
        }
    }

    fn copy(&mut self, sha: &CommitSha, role: ShaRole, cx: &mut Context<'_, Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(sha.as_str().to_owned()));
        self.copied = Some(role);
        let timer = cx
            .background_executor()
            .timer(submodule_metrics::COPIED_DURATION);
        self.copied_task = Some(cx.spawn(async move |this, cx| {
            timer.await;
            this.update(cx, |this, cx| {
                this.copied = None;
                cx.notify();
            })
            .ok();
        }));
        cx.notify();
    }

    fn copy_button(&self, sha: &CommitSha, role: ShaRole, cx: &Context<'_, Self>) -> AnyElement {
        let tokens = Theme::tokens(cx);
        let is_copied = self.copied == Some(role);
        let symbol = if is_copied {
            octicons::CHECK
        } else {
            octicons::COPY
        };
        let tooltip = if is_copied { COPIED } else { role.copy_label() };
        let sha = sha.clone();
        div()
            .id(SharedString::from(format!("copy-sha-{role:?}")))
            .role(Role::Button)
            .aria_label(role.copy_label())
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .min_w(submodule_metrics::COPY_BUTTON_MINIMUM_WIDTH)
            .rounded(tokens.button_border_radius)
            .text_color(tokens.secondary_button_text_color)
            .hover(|style| style.bg(tokens.secondary_button_hover_background))
            .cursor_pointer()
            .with_tooltip(tooltip, TooltipDirection::South)
            .on_click(cx.listener(move |this, _, _, cx| this.copy(&sha, role, cx)))
            .child(
                icon(symbol, submodule_metrics::COPY_ICON_HEIGHT)
                    .text_color(tokens.secondary_button_text_color),
            )
            .into_any_element()
    }

    fn spans(&self, spans: &[SubmoduleSpan], cx: &Context<'_, Self>) -> Vec<AnyElement> {
        let tokens = Theme::tokens(cx);
        let mut elements = Vec::new();
        for span in spans {
            let inlines: Rc<[Inline]> = match span {
                SubmoduleSpan::Text(text) => InlineBuilder::default().text(text).build(),
                SubmoduleSpan::Link { label, uri } => Rc::from([Inline::Link {
                    label: label.clone().into(),
                    uri: uri.clone().into(),
                }]),
                SubmoduleSpan::Sha { sha, role } => {
                    let reference = Inline::Reference(sha.short().to_owned().into());
                    elements.push(item(elements.len(), &reference, tokens));
                    elements.push(self.copy_button(sha, *role, cx));
                    continue;
                }
            };
            for inline in inlines.iter() {
                elements.push(item(elements.len(), inline, tokens));
            }
        }
        elements
    }

    fn item(
        &self,
        index: usize,
        submodule_item: &SubmoduleItem,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let tokens = Theme::tokens(cx);
        let font_size = tokens.font_size_md;
        let (symbol, color) = item_icon(submodule_item.icon, tokens);
        div()
            .id(("submodule-item", index))
            .flex()
            .flex_row()
            .items_start()
            .w_full()
            .text_size(font_size)
            .gap(font_size * submodule_metrics::SUBMODULE_ITEM_GAP_EMS)
            .mb(font_size * submodule_metrics::SUBMODULE_ITEM_MARGIN_BOTTOM_EMS)
            .child(
                icon(symbol, submodule_metrics::SUBMODULE_ICON_HEIGHT)
                    .flex_none()
                    .mt(font_size * submodule_metrics::SUBMODULE_ICON_MARGIN_TOP_EMS)
                    .text_color(color),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .items_center()
                    .flex_1()
                    .min_w_0()
                    .children(self.spans(&submodule_item.spans, cx)),
            )
            .into_any_element()
    }

    fn open_action(&self) -> Option<AnyElement> {
        let path = self.model.repository_path.clone()?;
        Some(
            SuggestedAction::new("submodule-open-repository", open_action_text())
                .emphasis(ActionEmphasis::Primary)
                .on_click(move |_, _, cx| open_or_add(path.clone(), cx))
                .into_any_element(),
        )
    }
}

fn title(tokens: &Tokens) -> AnyElement {
    div()
        .flex_none()
        .mb(tokens.spacing_double)
        .text_size(tokens.font_size_xl)
        .font_weight(FontWeight(f32::from(tokens.font_weight_light)))
        .line_height(relative(form::LINE_HEIGHT))
        .child(TITLE)
        .into_any_element()
}

impl Render for SubmoduleView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let tokens = Theme::tokens(cx);
        let model = Arc::clone(&self.model);
        let items = model
            .items
            .iter()
            .enumerate()
            .map(|(index, submodule_item)| self.item(index, submodule_item, cx));
        let content = div()
            .flex()
            .flex_col()
            .w_full()
            .max_w(metrics::INTERSTITIAL_CONTENT_MAXIMUM_WIDTH)
            .child(title(tokens))
            .children(items)
            .children(self.open_action());
        div()
            .id("submodule-diff")
            .role(Role::Group)
            .aria_label(TITLE)
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .items_center()
            .overflow_y_scroll()
            .p(tokens.spacing_quad)
            .bg(tokens.background_color)
            .child(content)
    }
}

pub(super) fn view_of(model: &Arc<SubmoduleDiffModel>, cx: &mut App) -> Entity<SubmoduleView> {
    let model = Arc::clone(model);
    cx.new(|_| SubmoduleView::new(model))
}
