use desktop_kit::{Theme, tokens::app_menu};
use gpui_kit::{
    Context, Keystroke, KeystrokeEvent, Modifiers, ModifiersChangedEvent, MouseDownEvent, Window,
};

use super::{
    AppMenuBar,
    navigation::{HeldModifiers, KeyOutcome, MenuKey},
};

const ALT_KEY: &str = "alt";

const fn held_modifiers(modifiers: Modifiers) -> HeldModifiers {
    let has_other =
        modifiers.control || modifiers.shift || modifiers.platform || modifiers.function;
    match (modifiers.alt, has_other) {
        (true, false) => HeldModifiers::AltOnly,
        (false, false) => HeldModifiers::Nothing,
        (true | false, true) => HeldModifiers::Other,
    }
}

fn is_alt_release(keystroke: &Keystroke) -> bool {
    keystroke.key == ALT_KEY && !keystroke.modifiers.modified()
}

const fn opens_menus(modifiers: Modifiers) -> bool {
    modifiers.alt && !modifiers.control && !modifiers.platform
}

const fn navigates_menus(modifiers: Modifiers) -> bool {
    !modifiers.alt && !modifiers.control && !modifiers.platform
}

impl AppMenuBar {
    pub(super) fn window_activation_changed(
        &mut self,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if !window.is_window_active() {
            self.navigation.window_deactivated();
            self.synchronize(window, cx);
        }
        cx.notify();
    }

    pub(super) fn focus_left(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if self.navigation.is_active() && !self.focus_handle.is_focused(window) {
            self.navigation.deactivate();
            self.synchronize(window, cx);
        }
    }

    pub(super) fn modifiers_changed(
        &mut self,
        event: &ModifiersChangedEvent,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if self.has_popup(cx) {
            self.navigation.cancel_alt();
            return;
        }
        let previous = self.navigation.clone();
        self.navigation
            .modifiers_changed(held_modifiers(event.modifiers));
        if self.navigation != previous {
            self.synchronize(window, cx);
        }
    }

    pub(super) fn keystroke_intercepted(
        &mut self,
        event: &KeystrokeEvent,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let keystroke = &event.keystroke;
        if window.window_handle() != self.window {
            return;
        }
        if is_alt_release(keystroke) {
            self.alt_released(window, cx);
            return;
        }
        if keystroke.is_modifier_key() {
            return;
        }
        self.navigation.other_key_pressed();
        if self.has_popup(cx) {
            return;
        }
        let is_handled = if opens_menus(keystroke.modifiers) {
            self.open_by_access_key(&keystroke.key, window, cx)
        } else if navigates_menus(keystroke.modifiers) {
            self.navigate(&keystroke.key, window, cx)
        } else {
            false
        };
        if is_handled {
            cx.stop_propagation();
        }
    }

    fn alt_released(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if !window.is_window_active() || self.has_popup(cx) {
            self.navigation.cancel_alt();
            return;
        }
        self.capture_focus_when_inactive(window, cx);
        self.navigation.alt_released();
        self.synchronize(window, cx);
    }

    fn open_by_access_key(
        &mut self,
        key: &str,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> bool {
        self.capture_focus_when_inactive(window, cx);
        let is_opened = self.navigation.open_by_access_key(key, &self.menus);
        self.synchronize(window, cx);
        is_opened
    }

    fn navigate(&mut self, key: &str, window: &mut Window, cx: &mut Context<'_, Self>) -> bool {
        let Some(key) = MenuKey::from_key(key) else {
            return false;
        };
        match self.navigation.key_pressed(key, &self.menus) {
            KeyOutcome::Ignored => false,
            KeyOutcome::Handled => {
                self.synchronize(window, cx);
                true
            }
            KeyOutcome::Execute(command) => {
                self.synchronize(window, cx);
                Self::execute(command, window, cx);
                true
            }
        }
    }

    pub(super) fn button_clicked(
        &mut self,
        button: usize,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if self.has_popup(cx) {
            return;
        }
        self.capture_focus_when_inactive(window, cx);
        self.navigation.button_clicked(button, &self.menus);
        self.synchronize(window, cx);
    }

    pub(super) fn button_hovered(
        &mut self,
        button: usize,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if self.navigation.is_active() {
            self.navigation.button_hovered(button, &self.menus);
            self.synchronize(window, cx);
        }
    }

    pub(super) fn item_hover_changed(
        &mut self,
        item: usize,
        is_hovered: bool,
        cx: &mut Context<'_, Self>,
    ) {
        if is_hovered {
            self.navigation.item_hovered(item, &self.menus);
        } else {
            self.navigation.item_unhovered(item);
        }
        cx.notify();
    }

    pub(super) fn item_clicked(
        &mut self,
        item: usize,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if let Some(command) = self.navigation.item_clicked(item, &self.menus) {
            self.synchronize(window, cx);
            Self::execute(command, window, cx);
        }
    }

    pub(super) fn overlay_pressed(
        &mut self,
        _event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        self.navigation.deactivate();
        self.synchronize(window, cx);
    }

    pub(super) fn pressed_outside(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if !self.navigation.is_active() {
            return;
        }
        let title_bar_bottom =
            Theme::tokens(cx).win32_title_bar_height - app_menu::TITLE_BAR_BORDER_WIDTH;
        let is_below_title_bar = event.position.y >= title_bar_bottom;
        if self.navigation.open_menu().is_some() && is_below_title_bar {
            return;
        }
        self.navigation.deactivate();
        self.synchronize(window, cx);
    }
}
