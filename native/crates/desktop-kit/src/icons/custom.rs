use super::{IconSymbol, IconVariant};

pub const ADD_AUTHOR: IconSymbol = IconSymbol::new(
    "add-author",
    &[IconVariant::new(
        13,
        18,
        "icons/add-author-13.svg",
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 13"><path d="M14 6V4.25a.75.75 0 0 1 1.5 0V6h1.75a.75.75 0 1 1 0 1.5H15.5v1.75a.75.75 0 0 1-1.5 0V7.5h-1.75a.75.75 0 1 1 0-1.5H14zM8.5 4a2.5 2.5 0 1 1-5 0 2.5 2.5 0 0 1 5 0zm.063 3.064a3.995 3.995 0 0 0 1.2-4.429A3.996 3.996 0 0 0 8.298.725a4.01 4.01 0 0 0-6.064 1.91 3.987 3.987 0 0 0 1.2 4.43A5.988 5.988 0 0 0 0 12.2a.748.748 0 0 0 .716.766.751.751 0 0 0 .784-.697 4.49 4.49 0 0 1 1.39-3.04 4.51 4.51 0 0 1 6.218 0 4.49 4.49 0 0 1 1.39 3.04.748.748 0 0 0 .786.73.75.75 0 0 0 .714-.8 5.989 5.989 0 0 0-3.435-5.136z"/></svg>"#,
    )],
);

pub const DEFAULT_AVATAR: IconSymbol = IconSymbol::new(
    "default-avatar",
    &[IconVariant::new(
        16,
        16,
        "icons/default-avatar-16.svg",
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><path d="M13 13.145a.844.844 0 0 1-.832.855H3.834A.846.846 0 0 1 3 13.142v-.856c0-2.257 3.333-3.429 3.333-3.429s.191-.35 0-.857c-.7-.531-.786-1.363-.833-3.429C5.644 2.503 7.056 2 8 2s2.356.502 2.5 2.571C10.453 6.637 10.367 7.47 9.667 8c-.191.506 0 .857 0 .857S13 10.03 13 12.286v.859z"/></svg>"#,
    )],
);

pub const FORCE_PUSH: IconSymbol = IconSymbol::new(
    "force-push",
    &[IconVariant::new(
        16,
        10,
        "icons/force-push-16.svg",
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 16"><path d="M0 6a.75.75 0 0 0 .974.714L4.469 3.22a.75.75 0 0 1 1.06 0l3.478 3.478a.75.75 0 0 0 .772-1.228L5.53 1.22a.75.75 0 0 0-1.06 0L.22 5.47A.75.75 0 0 0 0 6zm0 3a.75.75 0 0 0 1.28.53l2.97-2.97V14a.75.75 0 1 0 1.5 0V6.56l2.97 2.97a.75.75 0 0 0 1.06-1.06L5.53 4.22a.75.75 0 0 0-1.06 0L.22 8.47A.75.75 0 0 0 0 9z"/></svg>"#,
    )],
);

pub const STASH: IconSymbol = IconSymbol::new(
    "stash",
    &[IconVariant::new(
        16,
        16,
        "icons/stash-16.svg",
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><path d="M10.5 1.286h-9a.214.214 0 0 0-.214.214v9a.214.214 0 0 0 .214.214h9a.214.214 0 0 0 .214-.214v-9a.214.214 0 0 0-.214-.214zM1.5 0h9A1.5 1.5 0 0 1 12 1.5v9a1.5 1.5 0 0 1-1.5 1.5h-9A1.5 1.5 0 0 1 0 10.5v-9A1.5 1.5 0 0 1 1.5 0zm5.712 7.212a1.714 1.714 0 1 1-2.424-2.424 1.714 1.714 0 0 1 2.424 2.424zM2.015 12.71c.102.729.728 1.29 1.485 1.29h9a1.5 1.5 0 0 0 1.5-1.5v-9a1.5 1.5 0 0 0-1.29-1.485v1.442a.216.216 0 0 1 .004.043v9a.214.214 0 0 1-.214.214h-9a.216.216 0 0 1-.043-.004H2.015zm2 2c.102.729.728 1.29 1.485 1.29h9a1.5 1.5 0 0 0 1.5-1.5v-9a1.5 1.5 0 0 0-1.29-1.485v1.442a.216.216 0 0 1 .004.043v9a.214.214 0 0 1-.214.214h-9a.216.216 0 0 1-.043-.004H4.015z"/></svg>"#,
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

pub const DIFF_CHECK: IconSymbol = IconSymbol::new(
    "diff-check",
    &[IconVariant::new(
        12,
        12,
        "icons/diff-check-12.svg",
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 12 12"><path d="M10.5303 2.96967C10.8232 3.26256 10.8232 3.73744 10.5303 4.03033L5.03033 9.53033C4.73744 9.82322 4.26256 9.82322 3.96967 9.53033L1.46967 7.03033C1.17678 6.73744 1.17678 6.26256 1.46967 5.96967C1.76256 5.67678 2.23744 5.67678 2.53033 5.96967L4.5 7.93934L9.46967 2.96967C9.76256 2.67678 10.2374 2.67678 10.5303 2.96967Z"/></svg>"#,
    )],
);

pub const DIFF_DASH: IconSymbol = IconSymbol::new(
    "diff-dash",
    &[IconVariant::new(
        12,
        12,
        "icons/diff-dash-12.svg",
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 12 12"><path d="m1.3125 6c0-.41421.33579-.75.75-.75h7.875c.4142 0 .75.33579.75.75s-.3358.75-.75.75h-7.875c-.41421 0-.75-.33579-.75-.75z"/></svg>"#,
    )],
);

pub const NO_NEWLINE: IconSymbol = IconSymbol::new(
    "no-newline",
    &[IconVariant::new(
        8,
        16,
        "icons/no-newline-8.svg",
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 8"><path d="m 16,1 0,3 c 0,0.55 -0.45,1 -1,1 l -3,0 0,2 -3,-3 3,-3 0,2 2,0 0,-2 2,0 z M 8,4 C 8,6.2 6.2,8 4,8 1.8,8 0,6.2 0,4 0,1.8 1.8,0 4,0 6.2,0 8,1.8 8,4 Z M 1.5,5.66 5.66,1.5 C 5.18,1.19 4.61,1 4,1 2.34,1 1,2.34 1,4 1,4.61 1.19,5.17 1.5,5.66 Z M 7,4 C 7,3.39 6.81,2.83 6.5,2.34 L 2.34,6.5 C 2.82,6.81 3.39,7 4,7 5.66,7 7,5.66 7,4 Z"/></svg>"#,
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
    ADD_AUTHOR,
    DEFAULT_AVATAR,
    DIFF_CHECK,
    DIFF_DASH,
    FORCE_PUSH,
    NO_NEWLINE,
    STASH,
    SYNC_CLOCKWISE,
    TOOLTIP_CARET_DOWN,
    TOOLTIP_CARET_UP,
];
