use super::{IconSymbol, IconVariant};

pub const DEFAULT_AVATAR: IconSymbol = IconSymbol::new(
    "default-avatar",
    &[IconVariant::new(
        16,
        16,
        "icons/default-avatar-16.svg",
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><path d="M13 13.145a.844.844 0 0 1-.832.855H3.834A.846.846 0 0 1 3 13.142v-.856c0-2.257 3.333-3.429 3.333-3.429s.191-.35 0-.857c-.7-.531-.786-1.363-.833-3.429C5.644 2.503 7.056 2 8 2s2.356.502 2.5 2.571C10.453 6.637 10.367 7.47 9.667 8c-.191.506 0 .857 0 .857S13 10.03 13 12.286v.859z"/></svg>"#,
    )],
);

pub const TOOLTIP_CARET_DOWN: IconSymbol = IconSymbol::new(
    "tooltip-caret-down",
    &[IconVariant::new(
        6,
        12,
        "icons/tooltip-caret-down-6.svg",
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 12 6"><path d="M0 0h12L6 6z"/></svg>"#,
    )],
);

pub const TOOLTIP_CARET_UP: IconSymbol = IconSymbol::new(
    "tooltip-caret-up",
    &[IconVariant::new(
        6,
        12,
        "icons/tooltip-caret-up-6.svg",
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 12 6"><path d="M0 6h12L6 0z"/></svg>"#,
    )],
);

pub(crate) const ALL: &[IconSymbol] = &[DEFAULT_AVATAR, TOOLTIP_CARET_DOWN, TOOLTIP_CARET_UP];
