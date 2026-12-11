use desktop_state::AppState;
use gpui_kit::Context;

pub(crate) const fn apply(
    _name: &str,
    _state: &mut AppState,
    _cx: &mut Context<'_, AppState>,
) -> bool {
    false
}
