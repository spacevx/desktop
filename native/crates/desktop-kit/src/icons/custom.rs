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

pub const SYNC_CLOCKWISE: IconSymbol = IconSymbol::new(
    "sync-clockwise",
    &[IconVariant::new(
        16,
        16,
        "icons/sync-clockwise-16.svg",
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><path d="M8 2.5c1.645 0 3.123.722 4.131 1.869l-1.204 1.204a.25.25 0 0 0 .177.427h3.646a.25.25 0 0 0 .25-.25V2.104a.25.25 0 0 0-.427-.177l-1.38 1.38A7.001 7.001 0 0 0 1.05 7.16a.75.75 0 1 0 1.49.178A5.501 5.501 0 0 1 8 2.5zm6.294 5.505a.75.75 0 0 0-.833.656 5.501 5.501 0 0 1-9.592 2.97l1.204-1.204A.25.25 0 0 0 4.896 10H1.25a.25.25 0 0 0-.25.25v3.646c0 .223.27.335.427.177l1.38-1.38A7.001 7.001 0 0 0 14.95 8.84a.75.75 0 0 0-.657-.834z"/></svg>"#,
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

pub(crate) const ALL: &[IconSymbol] = &[
    DEFAULT_AVATAR,
    SYNC_CLOCKWISE,
    TOOLTIP_CARET_DOWN,
    TOOLTIP_CARET_UP,
];
