# Git credentials

Git never prompts in a terminal. When it needs a password, a passphrase or a
host key confirmation, it starts the `desktop-trampoline` executable, which
asks the running app over a local TCP connection. This is the design of
`app/src/lib/trampoline/` and of the C trampoline in
`vendor/desktop-trampoline`, rewritten in Rust.

The code is in `crates/desktop-git/src/trampoline/` (server, handlers, token
registry) and `crates/desktop-trampoline/` (the executable Git starts). Changes
here need the same care as `app/src/lib/trampoline/`.

## Flow

1. `TrampolineServer::bind` listens on `127.0.0.1` with a port chosen by the
   system. The app spawns `serve()` on its executor.
2. `TrampolineEnvironment` is installed on the `Git` handle with
   `Git::with_execution_environment`. For every command it creates a token in
   `TrampolineTokens` and adds these variables to the child process:
   `DESKTOP_PORT`, `DESKTOP_TRAMPOLINE_TOKEN`, an empty `GIT_ASKPASS`,
   `SSH_ASKPASS` and `DISPLAY`, `GIT_USER_AGENT`, and `GIT_CONFIG_PARAMETERS`
   with the user's value followed by `credential.helper=` (which clears the
   configured helpers) and the trampoline as the only helper.
3. Git starts the trampoline, either as the credential helper (first argument
   `--credential-helper`) or as the askpass program.
4. The trampoline sends its arguments, its mode, the token and, for the
   credential helper, its standard input. It prints what the server answers.
5. The server checks the token, then gives the request to the handler of that
   mode: `CredentialHelperHandler` or `AskpassHandler`.
6. When the Git command ends, or when its future is dropped, the token is
   revoked and its credential leases are released.

A request with an unknown token gets no answer and no handler runs. The
server also drops a request that exceeds `TrampolineLimits`, cannot be parsed
or takes longer than the request timeout.

## Wire format

Every value the trampoline sends ends with a NUL byte: the number of
arguments, each argument, the number of environment variables, then
`DESKTOP_TRAMPOLINE_IDENTIFIER=ASKPASS` or `CREDENTIALHELPER`, then
`DESKTOP_TRAMPOLINE_TOKEN=<token>`, then the standard input (at most 4096
bytes). The answer is raw bytes until the server closes the connection; the
trampoline keeps at most 4096 bytes and prints them up to the first NUL.

## What the app provides

`desktop-git` owns the protocol and the decision logic, not the storage or the
dialogs. The app implements four traits:

- `AccountStore`: the signed-in accounts, the repository at a path, and a
  leased token for an account.
- `CredentialStore`: generic credentials for hosts that are not GitHub.
- `SshSecretStore`: remembered SSH key passphrases and passwords.
- `Prompter`: the dialogs (unknown SSH host, passphrase, password, generic
  username and password, account choice).

`desktop-state/src/credentials/` implements them:

- `CredentialServices::start` binds the server, builds both handlers and
  returns the `Git` handle with the `TrampolineEnvironment` installed, so every
  command the app runs (fetch, pull, push, clone, ls-remote, submodules, hooks)
  carries a token. `desktop-app` calls it before the window opens and
  `Credentials::install` spawns `serve()` on the background executor. The
  executable is found next to the running exe or in its parent directory
  (`locate_trampoline`), as the hooks proxy is; without it Git runs without
  credentials and fails instead of prompting in a terminal.
- `TrampolineAccounts` answers the account questions from an
  `AccountCredentials` installed with `Credentials::install_accounts` (signed
  out until then) and from the repository list, kept in sync with `AppState`.
  `is_github_host` answers `false` until the GitHub API is ported.
- `GenericCredentials` and `StoredSshSecrets` keep secrets in a `SecretVault`.
  `WindowsCredentialVault` writes generic Windows credentials exactly as keytar
  does (target `<service>/<account>`, UTF-8 blob, enterprise persistence), with
  Desktop's service names: `GitHub - <endpoint>` for HTTPS passwords (the
  username is the `genericGitAuth/username/<endpoint>` preference),
  `GitHub Desktop - SSH key passphrases` keyed by the SHA-256 of the key file,
  and `GitHub Desktop - SSH user password` keyed by the user. Debug builds use
  Desktop's development names (`GitHub Desktop Dev`). Tests use `MemoryVault`.
- `ChannelPrompter` sends a `CredentialPopup` to the window and waits for the
  answer of the dialog. When no window listens, or when the popup is dropped
  without an answer, the prompt is cancelled, so Git never waits forever.
- `credential_popup_for_error` recognizes the push rejected for a workflow file
  and the SAML re-authorization of Desktop's error handlers.

A command started with `GitCommand::background()` never prompts.
`GitCommand::fallback_account` names the account to use for a path that is not
a known repository yet, which is how a clone authenticates.

## Secrets

Tokens, passwords and the standard input of a request are never logged. The
types that hold them (`TrampolineToken`, `GitAccount`, `Credential`,
`SecretResponse`, `TrampolineCommand`) implement `Debug` by hand and leave the
secret out. Keep it that way when adding a field.

## Differences from the TypeScript app

- One executable serves both modes. The TypeScript app ships a second copy
  named `git-credential-desktop` and sets `credential.helper=desktop`.
- A request with an invalid token closes the connection without invoking a
  handler, and requests are limited in size, count and duration.
- The SSH wrapper is not ported: it only does something on macOS.

## Tests

`crates/desktop-git/src/trampoline/` has unit tests for the parser, the
tokens, the server and both handlers, with in-memory stores from `fakes.rs`.
`crates/desktop-trampoline/tests/` runs the real executable: `protocol.rs`
against a test server, and `git_credentials/` through the bundled Git with
`git credential fill`, `approve` and `reject`. `http_remote/` runs
`git ls-remote` against a local HTTP server that asks for Basic
authentication, through `CredentialServices` and the real executable: the
prompt, the storage after `approve`, the failure after a cancelled prompt and
background commands. No test contacts a real host or starts Git Credential
Manager. The tests of `WindowsCredentialVault` and `desktop-win` write entries
named `GitHub Desktop Native Tests - ...` and delete them.
