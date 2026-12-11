use std::rc::Rc;

use desktop_kit::{
    LinkButton, Theme,
    icons::{icon, octicons},
    style::KitStyled,
    tokens::{Tokens, diff as metrics, typography},
};
use desktop_state::{AppState, PreferencesTab};
use gpui_kit::{
    AnyElement, App, ElementId, InteractiveElement, IntoElement, ParentElement, RenderOnce,
    SharedString, Styled, Window, div, relative,
};

const SPACE: char = ' ';
const NON_BREAKING_SPACE: &str = "\u{a0}";

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Inline {
    Word(SharedString),
    Reference(SharedString),
    Key(&'static str),
    Separator(&'static str),
    Alert,
    Link {
        label: SharedString,
        uri: SharedString,
    },
    PreferencesLink(SharedString, PreferencesTab),
}

#[derive(Default)]
pub(super) struct InlineBuilder {
    items: Vec<Inline>,
}

impl InlineBuilder {
    pub(super) fn text(mut self, text: &str) -> Self {
        self.items.extend(
            text.split_inclusive(SPACE)
                .map(|word| Inline::Word(word.replace(SPACE, NON_BREAKING_SPACE).into())),
        );
        self
    }

    pub(super) fn reference(mut self, text: &str) -> Self {
        self.items.push(Inline::Reference(text.to_owned().into()));
        self
    }

    pub(super) fn shortcut(mut self, keys: &[&'static str]) -> Self {
        for (index, key) in keys.iter().enumerate() {
            if index > 0 {
                self.items.push(Inline::Separator("+"));
            }
            self.items.push(Inline::Key(key));
        }
        self
    }

    pub(super) fn alert(mut self) -> Self {
        self.items.push(Inline::Alert);
        self
    }

    pub(super) fn link(mut self, label: &'static str, uri: &'static str) -> Self {
        self.items.push(Inline::Link {
            label: SharedString::new_static(label),
            uri: SharedString::new_static(uri),
        });
        self
    }

    pub(super) fn preferences_link(mut self, label: &'static str, tab: PreferencesTab) -> Self {
        self.items.push(Inline::PreferencesLink(
            SharedString::new_static(label),
            tab,
        ));
        self
    }

    pub(super) fn build(self) -> Rc<[Inline]> {
        self.items.into()
    }
}

#[derive(IntoElement)]
pub(super) struct InlineFlow {
    id: ElementId,
    items: Rc<[Inline]>,
}

impl InlineFlow {
    pub(super) fn new(id: impl Into<ElementId>, items: Rc<[Inline]>) -> Self {
        Self {
            id: id.into(),
            items,
        }
    }
}

fn reference(text: SharedString, tokens: &Tokens) -> AnyElement {
    div()
        .flex_none()
        .px(tokens.path_segment_padding)
        .rounded(tokens.border_radius)
        .bg(tokens.path_segment_background)
        .font_family(typography::MONOSPACE_FAMILY)
        .child(text)
        .into_any_element()
}

fn key(label: &'static str, tokens: &Tokens) -> AnyElement {
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .min_w(tokens.font_size * metrics::KEY_MINIMUM_WIDTH_EMS)
        .min_h(metrics::KEY_MINIMUM_HEIGHT)
        .px(metrics::KEY_PADDING_X)
        .py(metrics::KEY_PADDING_Y)
        .bordered(tokens.base_border)
        .rounded(tokens.border_radius)
        .line_height(relative(metrics::KEY_LINE_HEIGHT))
        .text_color(tokens.text_color)
        .child(label)
        .into_any_element()
}

pub(super) fn item(index: usize, inline: &Inline, tokens: &Tokens) -> AnyElement {
    match inline {
        Inline::Word(word) => div().flex_none().child(word.clone()).into_any_element(),
        Inline::Reference(text) => reference(text.clone(), tokens),
        Inline::Key(label) => key(label, tokens),
        Inline::Separator(text) => div().flex_none().child(*text).into_any_element(),
        Inline::Alert => icon(octicons::ALERT, metrics::STATUS_ICON_HEIGHT)
            .mr(tokens.spacing)
            .text_color(tokens.file_warning_color)
            .into_any_element(),
        Inline::Link { label, uri } => LinkButton::new(("inline-link", index), label.clone())
            .uri(uri.clone())
            .into_any_element(),
        Inline::PreferencesLink(label, tab) => {
            let tab = *tab;
            LinkButton::new(("inline-link", index), label.clone())
                .on_click(move |_, _, cx| {
                    AppState::global(cx).update(cx, |state, cx| state.show_preferences(tab, cx));
                })
                .into_any_element()
        }
    }
}

impl RenderOnce for InlineFlow {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = Theme::tokens(cx);
        div()
            .id(self.id)
            .flex()
            .flex_row()
            .flex_wrap()
            .items_center()
            .min_w_0()
            .children(
                self.items
                    .iter()
                    .enumerate()
                    .map(|(index, inline)| item(index, inline, tokens)),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::{Inline, InlineBuilder};

    #[test]
    fn keeps_the_spaces_between_words_when_splitting() {
        let items = InlineBuilder::default()
            .text("branch (")
            .reference("main")
            .text(") has")
            .shortcut(&["Ctrl", "P"])
            .build();
        assert_eq!(
            items.as_ref(),
            [
                Inline::Word("branch\u{a0}".into()),
                Inline::Word("(".into()),
                Inline::Reference("main".into()),
                Inline::Word(")\u{a0}".into()),
                Inline::Word("has".into()),
                Inline::Key("Ctrl"),
                Inline::Separator("+"),
                Inline::Key("P"),
            ]
        );
    }
}
