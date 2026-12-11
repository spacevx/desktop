use desktop_state::DiffBody;
use gpui_kit::{AnyView, App};

use super::{image_diff, submodule};

pub(crate) fn body_view_of(body: &DiffBody, cx: &mut App) -> Option<AnyView> {
    match body {
        DiffBody::Image(layout) => Some(image_diff::view_of(layout, cx).into()),
        DiffBody::Submodule(model) => Some(submodule::view_of(model, cx).into()),
        DiffBody::Text(_)
        | DiffBody::Empty(_)
        | DiffBody::Binary
        | DiffBody::TooLarge
        | DiffBody::Unrenderable => None,
    }
}
