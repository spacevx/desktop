# Application state

`desktop-state` replaces the stores of `app/src/lib/stores/`. The Dispatcher
and the single `AppStore` that re-emits the whole state are gone: state lives
in a few GPUI entities, and a view observes only the entity it renders.

The flow stays one-way. A view calls a method on an entity, the entity
changes its fields and calls `cx.notify()`, and the views that observe it
render again. Views never write a field directly and never run Git.

## Layers

| Layer    | Files                                                               | Depends on GPUI |
| -------- | ------------------------------------------------------------------- | --------------- |
| Pure     | `changes.rs`, `tip.rs`, parts of `snapshot.rs` and `repositories.rs` | No              |
| Loaders  | `snapshot.rs`, `operations.rs`, `repositories.rs`                   | No              |
| Entities | `app_state.rs`, `repository_state.rs` and their folders             | Yes             |

`gpui-kit` does not expose GPUI's test support, so an entity cannot be built
in a unit test. Everything worth testing is therefore a plain or `async`
function in the first two layers, and an entity method only starts that
function on the background executor and stores its result. Keep it that way:
logic added to an entity method is logic without a test.

## Services

`Services` is a GPUI global holding what the entities need from outside: the
`Git` handle of `desktop-git` and the `Storage` (the SQLite `Database` behind
a mutex, because a connection cannot be used from two threads at once).
`desktop-app` builds it at startup, before the first window opens. The
`scenes` example builds one with an in-memory database and an isolated Git
configuration.

## `AppState`

One instance, reached with `AppState::global(cx)`. It owns:

- the repository list, read from storage and sorted by display name;
- the selected repository, saved under the `last-selected-repository-id`
  preference, and one `Entity<RepositoryState>` per repository that has been
  selected, so a commit message draft survives switching repositories;
- the open foldout (`Foldout`), at most one;
- the popup stack (`Popup`); `current_popup` is the top one, and showing a
  popup closes the foldout;
- the sidebar width, saved under `sidebar-width`;
- the clone in progress (`CloningRepository`), at most one for now.

Adding a repository follows `AppStore._addRepositories`: the path is replaced
by the top-level working directory, a path already known (compared without
regard to case or separators) returns the existing repository, an unsafe
repository is added as missing, and other paths are reported together in one
message.

## `RepositoryState`

One per repository. `refresh` loads a `RepositorySnapshot` in the background
(status, tip, branches, remotes, default branch, last fetch time, author) and
applies it in one step. A refresh started while another is running replaces
it, so the latest one wins.

`ChangesState` is the port of `stores/updates/changes-state.ts`: it merges a
new status with the previous one so that the include/exclude choice of each
file and the selection survive a refresh, and it keeps the loaded diff while
the same single file stays selected. A diff that arrives for a file that is
no longer selected is dropped.

Operations (`commit`, `fetch`, `pull`, `push`, `checkout_branch`) run on the
background executor. Progress callbacks run on that thread too, so they send
`ProgressStep` values through a channel that a foreground task copies into
the entity. Every operation ends with a refresh.

## Errors

This crate is the one place where an error becomes text for the user. A
loader returns `StateError` (or `GitError`); the entity turns it into an
`ErrorNotice`. `RepositoryState` emits it as `RepositoryEvent::Error`, and
`AppState`, which subscribes to every repository it tracks, pushes
`Popup::Error`. Failures that the user cannot act on, such as saving a
preference, are only logged.

## Not ported yet

Background fetching, per-repository indicators for unselected repositories,
stashes, conflicts, multi-commit operations, accounts and everything GitHub
arrive with the phase that uses them.

## Tests

`cargo test -p desktop-state`. Loaders run against real temporary
repositories built by `src/test_support.rs`, which needs the bundled Git
(`cargo xtask fetch-git`). Storage-backed code uses an in-memory database.
