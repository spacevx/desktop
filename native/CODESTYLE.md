# Code style for the native rewrite

These rules apply to every Rust file under `native/`. Most are enforced by
`cargo fmt`, `cargo clippy` (see `[workspace.lints]` in `Cargo.toml`) and
`cargo xtask no-comments`. The rest are checked in review.

The target is Windows 10 and 11 only. Do not add `cfg` branches for other
operating systems.

## Comments

- No comments in `.rs` files: no `//`, no `/* */`, no `///`, no `//!`.
  `cargo xtask no-comments` fails on the first one.
- Carry intent with names, types and small functions. Architecture notes live
  in `native/docs/`.
- When a rule must be relaxed, say why in the attribute:
  `#[expect(clippy::some_lint, reason = "...")]`. `#[allow]` is forbidden.
- No commented-out code and no `TODO` markers. Open an issue instead.

## Safety

- `unsafe` is allowed in `crates/desktop-win` only. The workspace denies
  `unsafe_code`, and `cargo xtask unsafe-scope` fails when the `unsafe` keyword
  or an `unsafe_code` lint override appears in any other crate.
- Inside `desktop-win`, one `unsafe` block holds one FFI call. Wrap it in a
  safe function marked
  `#[expect(unsafe_code, reason = "<the invariant that makes it sound>")]`,
  and own every handle with an RAII type.
- Before writing `unsafe`, look for a safe wrapper on crates.io
  (`windows-registry`, `keyring`, `trash`, `opener`, WinRT APIs of `windows`).
- Outside tests: no `unwrap`, `expect`, `panic!`, `todo!`, `unimplemented!`,
  `unreachable!`, `dbg!`, `println!`, `eprintln!`, and no indexing or slicing
  that can panic. Use `get`, iterators and pattern matching.
- No `static mut`. Global state goes through GPUI `Global`s.

## Errors

- Each library crate exposes one `thiserror` error enum. `anyhow` is for
  binaries and `xtask` only.
- Propagate with `?`. Errors become user-facing messages in one place, in
  `desktop-state`.

## Types

- Use validated newtypes for identifiers: `CommitSha`, `BranchName`,
  `RemoteName`, `RepositoryPath`. Public signatures do not take a bare
  `String` for these.
- Prefer an enum to a `bool` parameter.
- `match` on workspace enums is exhaustive, with no `_` arm.
- No `as` conversions. Use `From`, `TryFrom` or a dedicated method.

## Structure

- One concept per file, at most 400 lines.
- Functions are at most 50 lines and take at most five parameters. Beyond
  that, pass an options struct.
- Use `foo.rs` with a `foo/` directory, never `mod.rs`.
- Default to `pub(crate)`. Re-export the public API explicitly from `lib.rs`.
- No glob imports except `gpui_kit::prelude::*`.
- Follow the Rust API Guidelines for names. No abbreviations. Booleans start
  with `is_`, `has_` or `can_`.

## Dependencies between crates

- `desktop-models` depends on no other workspace crate.
- `desktop-git`, `desktop-github`, `desktop-storage` and `desktop-highlight`
  do not depend on GPUI and are testable without a window.
- Only `desktop-state`, `desktop-kit`, `desktop-ui` and `desktop-app` depend
  on GPUI, always through `gpui-kit`.

## Performance

- Borrow by default. Share immutable text with `SharedString` or `Arc<str>`.
- No avoidable `clone()` or allocation inside `render`.
- All I/O, and any computation over one millisecond, runs on the background
  executor. The main thread never blocks.
- Every list is virtualized. Git output is parsed as a stream.
- Measure before optimizing: `criterion` benches for parsers and the diff.

## GPUI

- A view with state is an `Entity<T>` that implements `Render`. A stateless
  piece of UI is a `RenderOnce` component.
- `desktop-ui` contains no literal colour or dimension. Everything comes from
  the tokens in `desktop-kit`, which are generated from Desktop's SCSS.
- No business logic in `render`. Keep subscriptions in the view struct.
- Shortcuts and menu items dispatch typed GPUI actions.
- GPUI does not expose text content to assistive technology. Every
  interactive element needs an accessible name: `desktop-kit` components take
  their label in the constructor, and a raw element sets `aria_label`.
- Call `desktop_kit::init` right after `gpui_kit::init`, before opening a
  window. It registers the tooltip layer.

## Git

- Pass arguments as a slice, never as an interpolated string. Follow
  `docs/contributing/styleguide.md#git-command-arguments` for `--` and
  `--end-of-options`.
- Read Git output in its machine formats (`-z`, `--porcelain=v2`).

## Tests

- Unit tests sit at the bottom of the file they test. Integration tests go in
  `tests/`.
- Git tests run against real temporary repositories and reuse
  `app/test/fixtures/`. Parsers have snapshot tests.
- Views are tested with the GPUI test harness (`TestAppContext`).
- `unwrap`, `expect` and indexing are allowed in tests.

## Generated code

- `crates/desktop-kit/src/tokens/generated.rs` and
  `crates/desktop-kit/src/icons/octicons.rs` are written by
  `cargo xtask gen-tokens` and `cargo xtask gen-octicons`. Never edit them by
  hand; change the generator or the SCSS source and regenerate.
- Run `cargo xtask gen-tokens` after a change to `app/styles/_variables.scss`
  or `app/styles/themes/_dark.scss`.
- Generated files are exempt from the file length limit. Every other rule
  applies to them, including the absence of comments.
- A value that the SCSS writes as a literal instead of a variable, such as the
  window control colours, is declared by hand in `crates/desktop-kit/src/tokens/`.

## Tooling

- Versions are declared once in `[workspace.dependencies]`. `Cargo.lock` is
  committed.
- `cargo deny check` validates licences, advisories and duplicate versions.
- `rust-toolchain.toml` pins the Rust version.

Before finishing a change, run from `native/`:

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo xtask no-comments
cargo xtask unsafe-scope
cargo test --workspace
```
