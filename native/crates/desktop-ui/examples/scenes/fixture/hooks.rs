use std::path::{Path, PathBuf};

use anyhow::Result;
use desktop_git::Git;

use super::builder;

const PASSING_HOOK: &str = "#!/bin/sh\nprintf '\\033[1;34m==>\\033[0m Running \\033[1mlint\\033[0m on the staged files\\n'\nprintf '  \\033[32m\\342\\234\\223\\033[0m src/main.rs\\n'\nprintf '  \\033[33mwarning\\033[0m: unused variable `name`\\n'\nprintf '  \\033[36mhint\\033[0m: prefix it with an underscore\\n'\nprintf '\\033[38;5;208m256-colour orange\\033[0m, \\033[38;2;255;105;180mtrue colour pink\\033[0m, \\033[7m inverse \\033[0m, \\033[4munderlined\\033[0m\\n'\nprintf '\\033[1;30mbold black\\033[0m \\033[1;31mbold red\\033[0m \\033[41;97m white on red \\033[0m \\033[44m blue \\033[0m\\n'\nsleep 20\n";
const FAILING_HOOK: &str = "#!/bin/sh\nprintf '\\033[1;34m==>\\033[0m Running \\033[1mtests\\033[0m\\n'\nprintf '  \\033[32m\\342\\234\\223\\033[0m parses the configuration\\n'\nprintf '  \\033[31m\\342\\234\\227\\033[0m formats the summary\\n'\nprintf '\\n\\033[1;31merror\\033[0m: 1 test failed, 1 passed\\n'\nexit 1\n";

fn hooked_repository(git: &Git, root: &Path, name: &str, hook: &str) -> Result<PathBuf> {
    let work = builder(git, root, name, &[])?;
    work.write("notes.md", "# Notes\n")?;
    work.write("src/main.rs", "fn main() {}\n")?;
    work.commit("Start the notes")?;
    work.write(".git/hooks/pre-commit", hook)?;
    work.write("notes.md", "# Notes\n\nCommitted through a hook.\n")?;
    Ok(work.path)
}

pub(super) fn repositories(git: &Git, root: &Path) -> Result<Vec<PathBuf>> {
    Ok(vec![
        hooked_repository(git, root, "hooks-fixture", PASSING_HOOK)?,
        hooked_repository(git, root, "hooks-failing", FAILING_HOOK)?,
    ])
}
