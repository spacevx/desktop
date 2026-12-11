# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

GitHub Desktop is an Electron app written in strict TypeScript with React 16.
The default branch is `development`.

## Other instruction files

- `AGENTS.md`: before preparing or updating a team-authored PR, follow
  `.agents/skills/prepare-team-pr/SKILL.md`. Keep the sections of
  `.github/pull_request_template.md` and add the skill's `Team-authored review`
  section to the PR body, not to the template.
- `.github/copilot-instructions.md`: the full code style rules. The parts that
  are easy to get wrong are summarized under [Conventions](#conventions).
- `.github/skills/testing/SKILL.md`: test patterns, the list of test helpers,
  and the ad-hoc E2E workflow. Read it before writing tests.
- `.github/agents/deskocat.agent.md`: risk tiers by file.

## Commands

Node and npm versions are pinned in `.nvmrc` and `package.json` `engines`.

```sh
npm ci                 # also installs app/ deps, downloads Electron, inits submodules
npm run build:dev      # webpack dev compile + assemble the app in out/
npm start              # launch the app with the renderer served from a dev server (port 3000)

npm test                                          # all unit and UI component tests
npm test -- app/test/unit/git/clone-test.ts       # one file
npm test -- app/test/unit/ui                      # one directory, recursive
npm test -- --test-name-pattern="<pattern>"       # by test name
npm run test:script                               # tests for script/
npm run test:eslint                               # tests for the custom ESLint rules

npm run lint                                      # Prettier check + ESLint
npm run lint:fix                                  # rewrites files; run after code changes
npm exec -- tsc --noEmit                          # type-check app/
npm exec -- tsc -p app/src/highlighter --noEmit   # the highlighter has its own tsconfig
npm run markdownlint
```

- `npm start` hot-reloads the renderer only (reload the window with
  Ctrl/Cmd+Alt+R). After a change under `app/src/main-process/`, run
  `npm run build:dev` again and restart.
- E2E tests (Playwright, `app/test/e2e/*.e2e.ts`) need a production build:
  `npm run test:e2e:unpackaged`. A `build:dev` build cannot be used, because its
  `index.html` loads the renderer from the dev server.
- After changing stats fields or their serialization, run
  `npm run generate-example-usage-data` and
  `npm test -- app/test/unit/usage-data-test.ts`, then commit the regenerated
  `docs/process/usage-data.json`. Never edit that file by hand.

## Architecture

### Packages and bundles

There are two manifests, each with its own lockfile. The root `package.json`
holds build and tooling dependencies. `app/package.json` holds the
dependencies that ship in the app; add those with `npm install --prefix app`.
`vendor/` holds local `file:` packages such as `desktop-trampoline`.

`app/webpack.common.ts` defines five bundles, all emitted to `out/`:

| Bundle        | Entry                          | Runs as                    |
| ------------- | ------------------------------ | -------------------------- |
| `main`        | `app/src/main-process/main.ts` | Electron main process      |
| `renderer`    | `app/src/ui/index.tsx`         | The app window             |
| `crash`       | `app/src/crash/index.tsx`      | Crash reporter window      |
| `cli`         | `app/src/cli/main.ts`          | Command-line launcher      |
| `highlighter` | `app/src/highlighter/index.ts` | Syntax highlighting worker |

Build-time globals such as `__DARWIN__`, `__WIN32__`, `__DEV__`,
`__RELEASE_CHANNEL__` and `__PROCESS_KIND__` are webpack `DefinePlugin`
replacements produced by `app/app-info.ts` and typed in
`app/src/lib/globals.d.ts`. Tests get them from `app/test/globals.mts`. Code
guarded by `__DEV__` is removed from production builds.

Source is split into `app/src/lib/` (logic, stores, git, API),
`app/src/models/` (data types), `app/src/ui/` (React components, one folder per
feature) and `app/src/main-process/`. Styles are SASS in `app/styles/`, with
`app/styles/ui/` following the layout of `app/src/ui/`.

### State flow

Most of the app, including running Git, lives in the renderer. State moves in
one direction:

```text
React component → Dispatcher method → AppStore._method() → emitUpdate()
  → App.setState() → props down the tree
```

- `app/src/ui/dispatcher/dispatcher.ts` is the only entry point for changing
  state. Components receive the dispatcher as a prop.
- `app/src/lib/stores/app-store.ts` holds the state. The methods the
  dispatcher calls are prefixed with `_` and carry the comment
  `/** This shouldn't be called directly. See 'Dispatcher'. */`.
- `app/src/ui/app.tsx` is the root component and subscribes to `AppStore`.
- `app/src/ui/index.tsx` builds the object graph: the other stores in
  `app/src/lib/stores/` (accounts, repositories, pull requests, sign-in and so
  on) are passed into `AppStore`. Per-repository Git state lives in a
  `GitStore` obtained from `GitStoreCache`. Persistent data uses Dexie
  databases in `app/src/lib/databases/`.
- Errors go through `dispatcher.postError`, which runs the chain of handlers
  registered in `index.tsx` (defined in `app/src/ui/dispatcher/error-handlers.ts`).

To add a state-changing feature: add a public `Dispatcher` method, add the
matching `_method` on `AppStore`, mutate state there and call `emitUpdate()`.

### Dialogs

Every dialog is a member of the `Popup` union in `app/src/models/popup.ts`,
keyed by `PopupType`. Open one with `dispatcher.showPopup(...)`. `App` renders
it from one large `switch` in `app/src/ui/app.tsx` that ends in `assertNever`,
so a new `PopupType` needs a new `case` there. `docs/technical/dialogs.md`
covers the `Dialog` components and platform button order.

### Git

All Git commands go through `git()` in `app/src/lib/git/core.ts`, which runs
the Git bundled by `dugite`. Each operation has its own file in
`app/src/lib/git/`. Pass arguments as an array and follow the rules for `--`,
`--end-of-options` and canonical refs in
`docs/contributing/styleguide.md#git-command-arguments`.

Credentials are handled by the trampoline (`app/src/lib/trampoline/`). The app
points Git's askpass and credential helper at the `desktop-trampoline` binary,
which calls back to a local TCP server in the app (`trampoline-server.ts`).

### IPC

Channels are declared as types in `app/src/lib/ipc-shared.ts`:
`RequestChannels` for one-way messages and `RequestResponseChannels` for
invoke/handle pairs. Adding a channel means updating those types, the handler
in `app/src/main-process/main.ts`, and usually a typed proxy in
`app/src/ui/main-process-proxy.ts`.

Never import `ipcRenderer` or `ipcMain` from `electron`. Use the typed wrappers
`app/src/lib/ipc-renderer.ts` and `app/src/main-process/ipc-main.ts`; the main
wrapper rejects senders that are not registered in `trusted-ipc-sender.ts`.
Main-to-renderer messages use `app/src/main-process/ipc-webcontents.ts`.

### Feature flags

Flags are functions in `app/src/lib/feature-flag.ts`, usually built on
`enableBetaFeatures()` or `enableDevelopmentFeatures()`. Set
`GITHUB_DESKTOP_PREVIEW_FEATURES=1` to turn on preview features in a build.

### Copilot-assisted commits

`app/src/lib/assisted-commit/` implements a plan-first flow: the model only
proposes commit groups and messages, and Desktop performs and validates every
Git operation inside a recoverable transaction. Read
`docs/technical/assisted-commit-*.md` before changing it.
`app/src/lib/copilot-evaluation.ts` is the adapter used by the private
`desktop/copilot-evals` repository (`docs/technical/copilot-evaluations.md`).

## Tests

- Tests use the Node.js test runner (`node:test`) with `node:assert`, not Jest
  or Mocha. `script/test.mjs` runs files named `*-test.ts(x)`, loading
  `app/test/globals.mts` (jsdom, fake IndexedDB, a mocked `electron` module)
  and `.test.env`.
- Tests live in `app/test/unit/`, following the source tree. UI component
  tests live in `app/test/unit/ui/` as `.tsx`.
- Git tests run against real repositories. Use `setupEmptyRepository(t)` and
  `setupFixtureRepository(t, name)` from `app/test/helpers/repositories.ts`
  (fixtures are in `app/test/fixtures/`) instead of mocking Git.
- UI tests must import `render`, `screen` and `fireEvent` from
  `app/test/helpers/ui/render`, never from `@testing-library/react`. The
  wrapper installs polyfills and per-test cleanup.
- E2E specs written to validate a change are temporary. Delete them before
  committing, because CI runs every `*.e2e.ts` file in `app/test/e2e/`. Do not
  edit `app-launch.e2e.ts` unless asked.
- For a bug fix, write the failing test first.

## Conventions

The codebase mixes older and newer styles. New code follows these rules, most
of which ESLint enforces:

- Interface names start with `I` (`IRepository`).
- Use named exports only.
- Prefer functions and plain types over new classes, and string literal unions
  over new enums.
- Avoid `as`, non-null `!` and `any`. Narrow types instead, and use
  `assertNever` from `app/src/lib/fatal-error.ts` for exhaustive switches.
- Class members need explicit `public`, `private` or `protected`, in the
  order: static fields, static methods, instance fields, constructor, methods.
- React props and state types are `readonly`. Write JSX booleans explicitly
  (`visible={true}`). Do not create functions in `render`; use arrow-function
  class properties.
- Application code uses async Node APIs; a function that must be synchronous
  gets a `Sync` suffix. Scripts in `script/` prefer synchronous APIs.
- Document public APIs with `/** ... */` JSDoc: a short title line, a blank
  line, then details.

## Native rewrite (`native/`)

`native/` is a Cargo workspace that rewrites the app in Rust with GPUI, for
Windows 10 and 11 only, without any Copilot feature and without auto-update.
The TypeScript app stays the reference for behaviour and appearance, and
nothing under `app/` depends on `native/`.

Read `native/CODESTYLE.md` before writing Rust there. The rules that are
easiest to break: no comment of any kind in `.rs` files (doc comments
included), `unsafe` only in `crates/desktop-win`, no `unwrap`, `expect`, `as`
or indexing outside tests, and `#[expect(lint, reason = "...")]` instead of
`#[allow]`.

Run cargo from inside `native/`, where `rust-toolchain.toml` pins the
toolchain:

```sh
cargo run                                              # launch the app
cargo run -p desktop-ui --example checkpoints          # text input, native menu and accessibility probes
cargo run -p desktop-kit --example gallery              # every design system primitive, light and dark
cargo run -p desktop-ui --example scenes                # the app on a temporary fixture repository
cargo xtask fetch-git                                  # download the bundled Git into vendor/git (needed by the Git tests)
cargo test --workspace
cargo test -p desktop-kit icons::tests::rejects_unknown_assets   # one test
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo xtask no-comments                                # fails on any comment
cargo xtask unsafe-scope                               # fails on unsafe outside desktop-win
cargo deny check
```

- Architecture notes are in `native/docs/`: `git.md` (running Git),
  `credentials.md` (the credential trampoline), `storage.md` (SQLite) and
  `state.md` (the state entities that replace the stores).
- The crates mirror the TypeScript layout: `desktop-ui` follows
  `app/src/ui/`, `desktop-kit` is the design system (`app/styles/`,
  `app/src/ui/lib/`), `desktop-state` replaces the stores, `desktop-git`
  replaces `app/src/lib/git/` and `app/src/lib/trampoline/`,
  `desktop-storage` replaces `app/src/lib/databases/`, `desktop-win` wraps
  Win32 APIs. They are filled phase by phase, so several are still empty.
- Only `desktop-state`, `desktop-kit`, `desktop-ui` and `desktop-app` depend
  on GPUI, always through `gpui-kit` with default features off. Behaviour
  comes from `gpui_kit::base`; every visual is ours.
- The gallery reads `DESKTOP_GALLERY_THEME` (`dark`), `DESKTOP_GALLERY_SCENE`
  (`dialog`, `warning`, `select`, `popover`, or any other value for the second
  page) and `DESKTOP_GALLERY_INACTIVE` (open the window without activating
  it), so each state can be captured without input.
- The `scenes` example never touches the user's data: it builds its fixture
  repositories in a temporary directory and uses an in-memory database. It
  reads `DESKTOP_THEME` (`dark`), `DESKTOP_KEYSTROKES` (keystrokes replayed
  after start-up, such as `ctrl-g` or `alt`) and `DESKTOP_SCENE`. The scene
  names are the match arms in `examples/scenes/main.rs` and the
  `examples/scenes/*_scenes.rs` files: shell states (`blank`, `clean`,
  `sync`, `app-menu`, the foldouts), dialogs (`add`, `create`, `clone`,
  `remove`, `error`, `cloning`), the changes list (`changes-*`, `filter-*`),
  the diff (`diff-*`, `diff-options-*`, `highlight-*`, `image-*`), the
  history (`history-*`), discarding and stashing (`discard-*`, `stash-*`),
  the push/pull states (`clean-*`), branches and tags (`branches-*`),
  commit operations (`commits-*`), worktrees (`worktrees-*`), hooks
  (`hooks-*`), merging (`merge-*`), rebasing (`rebase-*`), cherry-picking
  (`cherry_pick-*`), squashing and reordering (`squash-*`) and branch
  comparison (`compare-*`). `cargo run` opens the real app on
  `%APPDATA%\GitHub Desktop Native`.
- `cargo xtask package` builds the release binaries and writes
  `target/dist/`: the app folder `GitHub Desktop Native/` (with the helpers,
  `uninstall.exe`, `git/` and `LICENSE.txt`), its zip and the per-user
  installer `GitHub Desktop Native Setup.exe`. `--debug` uses the dev profile
  and `--git <dir>` picks the Git distribution. Never run the installer or
  `uninstall.exe` on a development machine: they write the Start menu and
  `HKCU`. See `native/docs/packaging.md`.
- Colours and dimensions come from Desktop's SCSS. `cargo xtask gen-tokens`
  compiles `app/styles/_variables.scss` and `app/styles/themes/_dark.scss`
  into `crates/desktop-kit/src/tokens/generated.rs`, and
  `cargo xtask gen-octicons` writes `crates/desktop-kit/src/icons/octicons.rs`.
  Both read the npm packages installed by `npm ci`, or the directories given
  with `--primer-support` and `--octicons`. Never edit the generated files.

## Pull requests and release notes

- Do not edit `changelog.json`. Put a line in the PR's **Release notes**
  section instead: `Notes: [Fixed] ...` using `[New]`, `[Added]`, `[Fixed]`,
  `[Improved]` or `[Removed]`, written for users and without issue numbers.
  Use `Notes: no-notes` for internal changes.
- Changes to these areas carry the highest risk and need deep review:
  auto-update and installation (`squirrel-updater.ts`,
  `app/src/ui/lib/update-store.ts`), credentials (`app/src/lib/trampoline/`,
  `app/src/lib/git/authentication.ts`, `app/src/lib/ssh/`), destructive Git
  operations (`push`, `reset`, `rebase`, `cherry-pick`, `squash`, `revert` in
  `app/src/lib/git/`), and the IPC boundary.
- Report security issues through `SECURITY.md`, not public issues.
