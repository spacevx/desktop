use std::borrow::Cow;

use desktop_state::ChangesFilterVisibility;

use super::{availability::MenuContext, definition::ItemDefinition};
use crate::actions::Command;

const SHOW_CHANGES_FILTER: &str = "Show Toggle Chan&ges Filter";

pub(super) fn item_label(item: &ItemDefinition, context: &MenuContext) -> Cow<'static, str> {
    if item.command == Command::ToggleChangesFilter
        && context.changes_filter == ChangesFilterVisibility::Hidden
    {
        Cow::Borrowed(SHOW_CHANGES_FILTER)
    } else if item.command == Command::UpdateFromDefaultBranch {
        context.contribution_target.label()
    } else {
        Cow::Borrowed(context.label(item))
    }
}

#[cfg(test)]
mod tests {
    use desktop_state::ChangesFilterVisibility;

    use super::item_label;
    use crate::{
        actions::Command,
        app_menu::{availability::MenuContext, definition::item_for},
    };

    #[test]
    fn names_the_changes_filter_action_after_its_visibility() {
        let item = item_for(Command::ToggleChangesFilter).unwrap();
        let shown = MenuContext::default();
        let hidden = MenuContext {
            changes_filter: ChangesFilterVisibility::Hidden,
            ..MenuContext::default()
        };
        assert_eq!(item_label(item, &shown), "Hide Toggle Chan&ges Filter");
        assert_eq!(item_label(item, &hidden), "Show Toggle Chan&ges Filter");
    }
}
