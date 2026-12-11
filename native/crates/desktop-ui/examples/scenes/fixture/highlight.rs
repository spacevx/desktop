use std::path::{Path, PathBuf};

use anyhow::Result;
use desktop_git::Git;

use super::builder;

const TYPESCRIPT: &str = "import { Repository } from './models'\n\n/** Describes how a diff is shown. */\nexport interface IDiffOptions {\n  readonly showSideBySide: boolean\n  readonly tabSize: number\n}\n\nexport function describe(repository: Repository, count: number): string {\n  const label = count === 1 ? 'file' : 'files'\n  return `${repository.name}: ${count} ${label}`\n}\n";
const TYPESCRIPT_CHANGED: &str = "import { Repository } from './models'\n\n/** Describes how a diff is shown. */\nexport interface IDiffOptions {\n  readonly showSideBySide: boolean\n  readonly hideWhitespace: boolean\n  readonly tabSize: number\n}\n\nexport function describe(repository: Repository, count: number): string {\n  const label = count === 1 ? 'changed file' : 'changed files'\n  // Repositories without a name fall back to their path.\n  const name = repository.name ?? repository.path\n  return `${name}: ${count} ${label}`\n}\n";
const STYLESHEET: &str = "// Diff rows\n.diff-line {\n  color: var(--diff-text-color);\n  padding: 0 4px;\n\n  &.diff-add {\n    background: var(--diff-add-background-color);\n  }\n}\n";
const STYLESHEET_CHANGED: &str = "// Diff rows\n.diff-line {\n  color: var(--diff-text-color);\n  padding: 0 var(--spacing-half);\n\n  &.diff-add {\n    background: var(--diff-add-background-color);\n    font-weight: bold;\n  }\n}\n";
const PYTHON: &str = "#!/usr/bin/env python3\nimport sys\n\n\ndef main(arguments):\n    \"\"\"Print every argument.\"\"\"\n    for argument in arguments:\n        print(argument)\n    return 0\n";
const PYTHON_CHANGED: &str = "#!/usr/bin/env python3\nimport sys\n\n\ndef main(arguments):\n    \"\"\"Print every argument with its position.\"\"\"\n    for index, argument in enumerate(arguments):\n        print(f\"{index}: {argument}\")\n    return 0 if arguments else 1\n\n\nif __name__ == \"__main__\":\n    sys.exit(main(sys.argv[1:]))\n";
const MARKDOWN: &str = "# Highlight samples\n\nFiles used to preview **syntax highlighting**.\n\n> Colours come from `_diff.scss`.\n";
const MARKDOWN_CHANGED: &str = "# Highlight samples\n\nFiles used to preview **syntax highlighting** in diffs.\n\n> Colours come from `_diff.scss`.\n\n## Links\n\nSee <https://github.com/desktop/desktop> for the original.\n";
const HTML: &str = "<!DOCTYPE html>\n<html lang=\"en\">\n  <body>\n    <h1 class=\"title\">Hello</h1>\n  </body>\n</html>\n";
const HTML_CHANGED: &str = "<!DOCTYPE html>\n<html lang=\"en\">\n  <body>\n    <h1 class=\"title\" id=\"greeting\">Hello, world</h1>\n    <!-- A short introduction -->\n    <p>Welcome.</p>\n  </body>\n</html>\n";

const FILES: [(&str, &str, &str); 5] = [
    ("src/describe.ts", TYPESCRIPT, TYPESCRIPT_CHANGED),
    ("styles/diff.scss", STYLESHEET, STYLESHEET_CHANGED),
    ("scripts/arguments.py", PYTHON, PYTHON_CHANGED),
    ("README.md", MARKDOWN, MARKDOWN_CHANGED),
    ("index.html", HTML, HTML_CHANGED),
];

pub(super) fn repositories(git: &Git, root: &Path) -> Result<Vec<PathBuf>> {
    let work = builder(git, root, "highlight-samples", &[])?;
    for (path, original, _) in FILES {
        work.write(path, original)?;
    }
    work.commit("Add the highlight samples")?;
    for (path, _, changed) in FILES {
        work.write(path, changed)?;
    }
    Ok(vec![work.path])
}
