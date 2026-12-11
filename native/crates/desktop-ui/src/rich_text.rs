use desktop_state::MessagePart;
use gpui_kit::{FontWeight, HighlightStyle, Rgba, SharedString, StyledText};

pub(crate) fn text(value: &str) -> MessagePart {
    MessagePart::Text(value.to_owned())
}

pub(crate) fn strong(value: &str) -> MessagePart {
    MessagePart::Strong(value.to_owned())
}

pub(crate) fn plain_text(parts: &[MessagePart]) -> String {
    parts
        .iter()
        .map(|part| match part {
            MessagePart::Text(value) | MessagePart::Strong(value) => value.as_str(),
        })
        .collect()
}

pub(crate) fn rich_text(parts: &[MessagePart]) -> StyledText {
    styled(parts, None)
}

pub(crate) fn rich_text_with_strong_color(parts: &[MessagePart], color: Rgba) -> StyledText {
    styled(parts, Some(color))
}

fn styled(parts: &[MessagePart], color: Option<Rgba>) -> StyledText {
    let bold = HighlightStyle {
        font_weight: Some(FontWeight::BOLD),
        color: color.map(Into::into),
        ..HighlightStyle::default()
    };
    let mut content = String::new();
    let mut highlights = Vec::new();
    for part in parts {
        match part {
            MessagePart::Text(value) => content.push_str(value),
            MessagePart::Strong(value) => {
                let start = content.len();
                content.push_str(value);
                highlights.push((start..content.len(), bold));
            }
        }
    }
    StyledText::new(SharedString::from(content)).with_highlights(highlights)
}
