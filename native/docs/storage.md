# Storage

`desktop-storage` replaces the Dexie databases of `app/src/lib/databases/` and
the preferences the TypeScript app keeps in `localStorage`. It does not depend
on GPUI.

## One SQLite file

Everything lives in one SQLite database, opened with `Database::open`. The
default location is `%APPDATA%\GitHub Desktop Native\desktop.sqlite3`
(`default_database_path`), so the native app and the Electron app never share
data. Nothing is migrated from the Electron app.

SQLite is compiled into the binary (`rusqlite` with the `bundled` feature). A
connection runs in WAL mode with `synchronous=NORMAL`, enforces foreign keys
and waits up to five seconds on a locked database.

A `Database` can move to another thread but cannot be used from two at once.
Calls are synchronous: run them on the background executor.

## Schema and migrations

The schema is a list of SQL scripts in `src/schema/`, applied in order inside
one `BEGIN IMMEDIATE` transaction. `PRAGMA user_version` holds the number of
scripts already applied. A script that fails rolls the whole upgrade back, and
a database written by a newer version is refused with
`StorageError::UnsupportedSchemaVersion`.

To change the schema, add a `version_<n>.sql` script and append it to
`MIGRATIONS` in `src/schema.rs`. Never edit a script that has shipped.

Version 1 starts from the latest Dexie schema, so the upgrade steps of the
Electron app are not reproduced. Every table is `STRICT`.

| Table                        | Dexie store               | Key                              |
| ---------------------------- | ------------------------- | -------------------------------- |
| `owners`                     | `owners`                  | `id`, unique `key`               |
| `github_repositories`        | `gitHubRepositories`      | `id`, unique owner, name, login  |
| `repositories`               | `repositories`            | `id`, unique `path`              |
| `protected_branches`         | `protectedBranches`       | repository and branch name       |
| `pull_requests`              | `pullRequests`            | base repository and number       |
| `pull_requests_last_updated` | `pullRequestsLastUpdated` | repository                       |
| `mentionables`               | `mentionables`            | repository and login             |
| `mentionable_cache`          | `mentionableCache`        | repository                       |
| `issues`                     | `issues`                  | `id`, unique repository, number  |
| `preferences`                | `localStorage`            | `key`                            |

Differences from Dexie that callers can observe:

- Foreign keys exist. A row that points at a missing owner or GitHub
  repository is rejected, and deleting a GitHub repository removes its cached
  pull requests, issues and mentionables.
- Dates are stored as Unix milliseconds and exposed as `SystemTime`.
- Branch names and commit SHAs are read back through `BranchName` and
  `CommitSha`, so a stored value that is not valid is an error.
- The account login of a GitHub repository is stored in lower case.

## Modules

There is one module per table. Each function takes `&Database` first and
returns `Result<_, StorageError>`. `Database::transaction` groups several
calls; nested calls use savepoints.

`preferences` is a typed key-value table with the helpers of
`app/src/lib/local-storage.ts`: strings, booleans, integers, floats, lists,
enums through the `PreferenceEnum` trait and JSON objects through `serde`. A
scalar getter returns `None` when the key is missing or cannot be read as the
requested type, and a list getter returns an empty list; the caller supplies
the default.

## Tests

Unit tests sit next to each module and use `Database::open_in_memory`.
`tests/store_flows.rs` covers the flows of
`app/test/unit/repositories-store-test.ts` across several tables.
