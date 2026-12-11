use gpui_kit::{
    App, Global,
    base::{self, ThemeAppearance},
};

use crate::tokens::{
    DARK, LIGHT, Tokens,
    form::{self, ControlPalette},
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Appearance {
    #[default]
    Light,
    Dark,
}

impl Appearance {
    #[must_use]
    pub const fn toggled(self) -> Self {
        match self {
            Self::Light => Self::Dark,
            Self::Dark => Self::Light,
        }
    }

    const fn tokens(self) -> &'static Tokens {
        match self {
            Self::Light => &LIGHT,
            Self::Dark => &DARK,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Theme {
    appearance: Appearance,
}

impl Global for Theme {}

impl Theme {
    pub fn install(appearance: Appearance, cx: &mut App) {
        cx.set_global(Self { appearance });
        synchronize_base_theme(appearance, cx);
        cx.refresh_windows();
    }

    pub fn appearance(cx: &App) -> Appearance {
        cx.try_global::<Self>()
            .map_or_else(Appearance::default, |theme| theme.appearance)
    }

    pub fn tokens(cx: &App) -> &'static Tokens {
        Self::appearance(cx).tokens()
    }

    pub fn controls(cx: &App) -> &'static ControlPalette {
        match Self::appearance(cx) {
            Appearance::Light => &form::LIGHT_CONTROLS,
            Appearance::Dark => &form::DARK_CONTROLS,
        }
    }
}

fn synchronize_base_theme(appearance: Appearance, cx: &mut App) {
    if !cx.has_global::<base::Theme>() {
        return;
    }
    let tokens = appearance.tokens();
    let theme = base::Theme::global_mut(cx);
    theme.appearance = match appearance {
        Appearance::Light => ThemeAppearance::Light,
        Appearance::Dark => ThemeAppearance::Dark,
    };
    let colors = &mut theme.tokens.colors;
    colors.background = tokens.background_color.into();
    colors.foreground = tokens.text_color.into();
    colors.surface = tokens.box_background_color.into();
    colors.surface_foreground = tokens.text_color.into();
    colors.muted_foreground = tokens.box_placeholder_color.into();
    colors.border = tokens.box_border_color.into();
    colors.accent = tokens.accent_color.into();
    colors.selection = tokens.accent_color.into();
    colors.ring = tokens.focus_color.into();
    colors.destructive = tokens.error_color.into();
}
