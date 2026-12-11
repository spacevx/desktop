# Running Git

`desktop-git` replaces `app/src/lib/git/`. It never links a Git library: every
operation starts the bundled `git.exe`, as the TypeScript app does through
`dugite`.

## The bundled Git

`cargo xtask fetch-git` downloads the `dugite-native` archive pinned in
`xtask/src/git_distribution.rs`, checks its SHA-256 and extracts it into
`native/vendor/git`, which is ignored by the repository. The pinned release is
the one `dugite` ships in `app/package-lock.json`; update both together.

`GitInstallation::locate()` reads `LOCAL_GIT_DIRECTORY` first and falls back to
a `git` folder next to the executable. Inside that folder the binary is
`cmd/git.exe` and the helpers are under `ucrt64/`.

## One entry point

`Git::run(GitCommand)` mirrors `git()` in `app/src/lib/git/core.ts`:

- The child environment is the process environment, then `TERM=dumb`, the
  variables of the `Git` handle, the variables of the command and the variables
  of the execution session, in that order. `PATH` gets the bundled `bin`
  folders in front and `GIT_EXEC_PATH` points at the bundled `git-core`.
- Standard output and standard error are read concurrently. The last 256 KiB of
  both, in arrival order, form the terminal output used in error messages.
- An exit code outside `success_exit_codes` is parsed with the `dugite` error
  table (`GitErrorKind::parse`, first match wins, standard error before
  standard output). The call succeeds when the parsed error is listed in
  `expected_errors`; otherwise it returns `GitError::Command` whose message is
  the description from `description_for_error`, or the raw output when there is
  none.
- The process is killed when the future is dropped, which is how an operation
  is cancelled.

`ExecutionEnvironment` is the hook for the credential trampoline: a session is
opened before the process starts, contributes environment variables, can
replace the description of a failure, and is closed with the outcome. See
[credentials.md](credentials.md).

An operation that refuses a request before starting Git, such as a clone into
a system folder, returns `GitError::Refused` with a message written for the
user.

## Operations

Each operation is an `async fn` taking `&Git` and usually a `&Repository`, in a
module named after its TypeScript file. Arguments are passed one by one and
outputs are read in their machine formats (`-z`, `--porcelain=v2`,
`LogFormat`, `ForEachRefFormat`).

Progress comes from standard error: `GitCommand::on_progress` feeds each line
to a `GitProgressParser` built from the weighted steps of the operation
(`FETCH_STEPS`, `CLONE_STEPS` and so on).

`env_for_remote_operation` disables terminal prompts and, when the `Git` handle
has a `ProxyResolver`, sets `http_proxy` or `https_proxy` unless the user
already set one.

## Tests

Tests run the bundled Git against real repositories in temporary folders, so
`cargo xtask fetch-git` must run once before `cargo test`. `test_support`
copies fixtures from `app/test/fixtures` (renaming `_git` to `.git`), creates
empty repositories, and builds a `Git` handle with a fixed identity and an
isolated global configuration.
