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

## Hooks

`desktop-git/src/hooks/` ports `app/src/lib/hooks/`, the hooks environment
that Desktop enables by default in development and beta builds
(`enableHooksByDefault`). It is on whenever the app finds
`desktop-process-proxy.exe` and `printenvz.exe` next to its executable
(`HookInterception::locate`, installed with `Git::with_hook_interception`);
without them Git runs the hooks itself, as Desktop does when the preference is
off. The preferences that choose another shell or turn off the cache are not
ported: the shell is Git Bash and the environment is cached, the defaults.

`run_with_hooks` wraps a command that names the hooks it intercepts (commit:
`pre-commit`, `prepare-commit-msg`, `commit-msg`, `post-commit`,
`pre-auto-gc`, and `post-rewrite` when amending; push: `pre-push`):

1. `get_repository_hooks` lists the files of `core.hooksPath`, or of
   `rev-parse --git-path hooks`, whose name without `.exe` is a hook Git knows
   and is intercepted.
2. For each one, `desktop-process-proxy.exe` is copied as `<hook>.exe` into a
   new `desktop-git-hooks-*` folder in the temporary directory, removed when
   the command ends.
3. A listener is bound on `127.0.0.1` for this command only, with a random
   token. Git gets `'core.hooksPath=<folder>'` appended to
   `GIT_CONFIG_PARAMETERS`, `PROCESS_PROXY_PORT` and `PROCESS_PROXY_TOKEN`.
4. When Git starts a hook, the proxy sends its token, arguments, environment,
   working directory and standard input. A request with another token is
   dropped.
5. The app runs `git hook run <name> [--ignore-missing] [--to-stdin=<file>] --
   <arguments>` with the bundled Git, streams its standard error back to the
   proxy, which writes it to Git, reports `Started`, `Finished` or `Failed` to
   the progress callback, then sends the exit code. When a hook fails and its failure is not ignored by design
   (`post-commit`, `post-checkout`, ...), the failure callback decides between
   aborting and ignoring; ignoring makes the proxy exit with 0.

The hook process never inherits the app's environment. It gets:

- the environment of a Git Bash login shell (`bash.exe -ilc`, started with
  only `PATHEXT`, which runs `printenvz.exe` and prints the variables between
  markers). Git Bash is found next to the `git` on `PATH` or from
  `HKLM\SOFTWARE\GitForWindows\InstallPath`; without it the hook fails with
  Desktop's message. The result is cached per working directory.
- `GIT_EXEC_PATH` from `git --exec-path` of the system Git when the shell did
  not set it.
- the `GIT_*` and `GITHEAD_*` variables Git passed to the proxy, except
  `GIT_SYSTEM_CONFIG`, `GIT_EXEC_PATH`, `GIT_TEMPLATE_DIR`,
  `GIT_CONFIG_PARAMETERS`, `GIT_ASKPASS`, `GIT_SSH_COMMAND` and
  `GIT_USER_AGENT`. The trampoline variables never match.
- `GITHUB_DESKTOP=1`, and `GIT_CONFIG_PARAMETERS` only when the command itself
  set one.

The single-quoted `core.hooksPath` value escapes quotes, which the TypeScript
app leaves as a TODO. `GitCommand::on_output` streams standard output and
standard error, which the commit progress dialog shows.

## Tests

Tests run the bundled Git against real repositories in temporary folders, so
`cargo xtask fetch-git` must run once before `cargo test`. `test_support`
copies fixtures from `app/test/fixtures` (renaming `_git` to `.git`), creates
empty repositories, and builds a `Git` handle with a fixed identity and an
isolated global configuration.
