use std::{
    fmt::Write as _,
    path::{Path, PathBuf},
};

use anyhow::Result;
use desktop_git::Git;

use super::builder;

const EXPANDABLE_LINES: usize = 120;
const POINT: &str = "use std::fmt;\n\npub struct Point {\n    pub x: i32,\n    pub y: i32,\n}\n\nimpl fmt::Display for Point {\n    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {\n        write!(f, \"({}, {})\", self.x, self.y)\n    }\n}\n\npub fn origin() -> Point {\n    Point { x: 0, y: 0 }\n}\n\npub fn distance(a: &Point, b: &Point) -> f64 {\n    let dx = f64::from(a.x - b.x);\n    let dy = f64::from(a.y - b.y);\n    (dx * dx + dy * dy).sqrt()\n}\n";
const POINT_CHANGED: &str = "use std::fmt;\n\npub struct Point {\n    pub x: i64,\n    pub y: i64,\n    pub z: i64,\n}\n\nimpl fmt::Display for Point {\n    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {\n        write!(f, \"({}, {}, {})\", self.x, self.y, self.z)\n    }\n}\n\npub fn distance(a: &Point, b: &Point) -> f64 {\n    let dx = (a.x - b.x) as f64;\n    let dy = (a.y - b.y) as f64;\n    let dz = (a.z - b.z) as f64;\n    (dx * dx + dy * dy + dz * dz).sqrt()\n}\n";
const SPACING: &str = "first line\nsecond line\n\tindented line\nfourth line\nfifth line\n";
const SPACING_CHANGED: &str =
    "first line  \nsecond   line\n    indented line\nfourth line changed\nfifth line\n";

fn expandable(changed: bool) -> String {
    let mut text = String::new();
    for index in 1..=EXPANDABLE_LINES {
        let is_changed = changed && (index == 40 || index == 90);
        if is_changed {
            let _ = writeln!(text, "    let value_{index} = recompute({index});");
        } else {
            let _ = writeln!(text, "    let value_{index} = compute({index});");
        }
    }
    text
}

pub(super) fn repositories(git: &Git, root: &Path) -> Result<Vec<PathBuf>> {
    let work = builder(git, root, "diff-options", &[])?;
    work.write("src/point.rs", POINT)?;
    work.write("src/expand.rs", expandable(false))?;
    work.write("spacing.txt", SPACING)?;
    work.commit("Add the diff option samples")?;
    work.write("src/point.rs", POINT_CHANGED)?;
    work.write("src/expand.rs", expandable(true))?;
    work.write("spacing.txt", SPACING_CHANGED)?;
    Ok(vec![work.path])
}
