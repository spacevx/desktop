mod arguments;
mod git_distribution;
mod octicons;
mod package;
mod rust_file;
mod source_rules;
mod tokens;
mod workspace;

use anyhow::{Result, bail};

const USAGE: &str =
    "usage: cargo xtask <no-comments | unsafe-scope | gen-tokens | gen-octicons | fetch-git | package> [options]

  no-comments                      fail when a Rust source file contains a comment
  unsafe-scope                     fail when `unsafe` appears outside crates/desktop-win
  gen-tokens [--primer-support D]  regenerate design tokens from app/styles
  gen-octicons [--octicons D]      regenerate the octicon table from @primer/octicons
  fetch-git                        download the bundled Git distribution into vendor/git
  package [--debug] [--git D]      build the app folder, its zip and the installer in target/dist";

fn main() -> Result<()> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let Some((command, options)) = arguments.split_first() else {
        bail!("{USAGE}");
    };
    match command.as_str() {
        "no-comments" => source_rules::no_comments(),
        "unsafe-scope" => source_rules::unsafe_scope(),
        "gen-tokens" => tokens::run(options),
        "gen-octicons" => octicons::run(options),
        "fetch-git" => git_distribution::run(),
        "package" => package::run(options),
        unknown => bail!("unknown command `{unknown}`\n\n{USAGE}"),
    }
}
