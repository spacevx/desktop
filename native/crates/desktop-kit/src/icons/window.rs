use super::{IconSymbol, IconVariant};

pub const CLOSE: IconSymbol = IconSymbol::new(
    "window-close",
    &[IconVariant::new(
        10,
        10,
        "icons/window-close-10.svg",
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><path d="M 0,0 0,0.7 4.3,5 0,9.3 0,10 0.7,10 5,5.7 9.3,10 10,10 10,9.3 5.7,5 10,0.7 10,0 9.3,0 5,4.3 0.7,0 Z"/></svg>"#,
    )],
);

pub const MAXIMIZE: IconSymbol = IconSymbol::new(
    "window-maximize",
    &[IconVariant::new(
        10,
        10,
        "icons/window-maximize-10.svg",
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><path d="M 0,0 0,10 10,10 10,0 Z M 1,1 9,1 9,9 1,9 Z"/></svg>"#,
    )],
);

pub const MINIMIZE: IconSymbol = IconSymbol::new(
    "window-minimize",
    &[IconVariant::new(
        10,
        10,
        "icons/window-minimize-10.svg",
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><path d="M 0,5 10,5 10,6 0,6 Z"/></svg>"#,
    )],
);

pub const RESTORE: IconSymbol = IconSymbol::new(
    "window-restore",
    &[IconVariant::new(
        10,
        10,
        "icons/window-restore-10.svg",
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><path d="m 2,1e-5 0,2 -2,0 0,8 8,0 0,-2 2,0 0,-8 z m 1,1 6,0 0,6 -1,0 0,-5 -5,0 z m -2,2 6,0 0,6 -6,0 z"/></svg>"#,
    )],
);

pub(crate) const ALL: &[IconSymbol] = &[CLOSE, MAXIMIZE, MINIMIZE, RESTORE];
