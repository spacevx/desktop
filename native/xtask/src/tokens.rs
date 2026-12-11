mod color;
mod css;
mod emit;
mod scss;
mod value;

use std::io::{self, Write};

use anyhow::{Result, bail};

use crate::{arguments, rust_file, workspace};

const GENERATED_FILE: &str = "crates/desktop-kit/src/tokens/generated.rs";
const LIGHT_SELECTOR: &str = ":root";
const DARK_SELECTOR: &str = "body.theme-dark";

pub(crate) fn run(options: &[String]) -> Result<()> {
    let repository = workspace::repository_root()?;
    let primer_support = arguments::path_option(options, "--primer-support")
        .unwrap_or_else(|| repository.join("app/node_modules/primer-support"));
    if !primer_support
        .join("lib/variables/color-system.scss")
        .is_file()
    {
        bail!(
            "primer-support not found in {}; run `npm ci` or pass --primer-support <directory>",
            primer_support.display()
        );
    }

    let stylesheet = scss::compile(&repository.join("app/styles"), &primer_support)?;
    let light = css::custom_properties(&stylesheet, LIGHT_SELECTOR);
    let dark = css::custom_properties(&stylesheet, DARK_SELECTOR);
    if light.is_empty() || dark.is_empty() {
        bail!("no custom property found for `{LIGHT_SELECTOR}` or `{DARK_SELECTOR}`");
    }

    let themes = value::resolve_themes(&light, &dark);
    let target = workspace::native_root()?.join(GENERATED_FILE);
    rust_file::write_formatted(&target, &emit::module(&themes.tokens))?;

    let mut output = io::stdout().lock();
    writeln!(
        output,
        "{} tokens written to {GENERATED_FILE}",
        themes.tokens.len()
    )?;
    writeln!(
        output,
        "{} properties have no typed form yet:",
        themes.skipped.len()
    )?;
    for name in &themes.skipped {
        writeln!(output, "  {name}")?;
    }
    Ok(())
}
