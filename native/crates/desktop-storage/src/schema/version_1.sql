CREATE TABLE owners (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    key TEXT NOT NULL UNIQUE,
    login TEXT NOT NULL,
    endpoint TEXT NOT NULL,
    kind TEXT CHECK (kind IN ('User', 'Organization'))
) STRICT;

CREATE TABLE github_repositories (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    owner_id INTEGER NOT NULL REFERENCES owners (id),
    name TEXT NOT NULL,
    account_login TEXT NOT NULL DEFAULT '',
    is_private INTEGER CHECK (is_private IN (0, 1)),
    html_url TEXT,
    clone_url TEXT,
    parent_id INTEGER REFERENCES github_repositories (id) ON DELETE SET NULL,
    last_prune_date INTEGER,
    has_issues_enabled INTEGER CHECK (has_issues_enabled IN (0, 1)),
    is_archived INTEGER CHECK (is_archived IN (0, 1)),
    permission TEXT CHECK (permission IN ('read', 'write', 'admin')),
    UNIQUE (owner_id, name, account_login)
) STRICT;

CREATE INDEX github_repositories_parent_id ON github_repositories (parent_id);

CREATE TABLE protected_branches (
    repository_id INTEGER NOT NULL REFERENCES github_repositories (id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    PRIMARY KEY (repository_id, name)
) STRICT, WITHOUT ROWID;

CREATE TABLE repositories (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    path TEXT NOT NULL UNIQUE,
    github_repository_id INTEGER REFERENCES github_repositories (id) ON DELETE SET NULL,
    alias TEXT,
    is_missing INTEGER NOT NULL DEFAULT 0 CHECK (is_missing IN (0, 1)),
    login TEXT,
    account_endpoint TEXT,
    git_dir TEXT,
    main_worktree_path TEXT,
    last_stash_check_date INTEGER,
    fork_contribution_target TEXT CHECK (fork_contribution_target IN ('parent', 'self')),
    is_tutorial_repository INTEGER NOT NULL DEFAULT 0 CHECK (is_tutorial_repository IN (0, 1))
) STRICT;

CREATE INDEX repositories_github_repository_id ON repositories (github_repository_id);

CREATE TABLE pull_requests (
    base_repository_id INTEGER NOT NULL REFERENCES github_repositories (id) ON DELETE CASCADE,
    number INTEGER NOT NULL,
    title TEXT NOT NULL,
    body TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    head_repository_id INTEGER NOT NULL REFERENCES github_repositories (id) ON DELETE CASCADE,
    head_ref TEXT NOT NULL,
    head_sha TEXT NOT NULL,
    base_ref TEXT NOT NULL,
    base_sha TEXT NOT NULL,
    author TEXT NOT NULL,
    is_draft INTEGER NOT NULL CHECK (is_draft IN (0, 1)),
    PRIMARY KEY (base_repository_id, number)
) STRICT, WITHOUT ROWID;

CREATE INDEX pull_requests_head_repository_id ON pull_requests (head_repository_id);

CREATE TABLE pull_requests_last_updated (
    repository_id INTEGER PRIMARY KEY REFERENCES github_repositories (id) ON DELETE CASCADE,
    last_updated INTEGER NOT NULL
) STRICT;

CREATE TABLE mentionables (
    github_repository_id INTEGER NOT NULL REFERENCES github_repositories (id) ON DELETE CASCADE,
    login TEXT NOT NULL,
    name TEXT,
    email TEXT NOT NULL,
    avatar_url TEXT NOT NULL,
    PRIMARY KEY (github_repository_id, login)
) STRICT, WITHOUT ROWID;

CREATE TABLE mentionable_cache (
    github_repository_id INTEGER PRIMARY KEY REFERENCES github_repositories (id) ON DELETE CASCADE,
    last_updated INTEGER NOT NULL,
    etag TEXT
) STRICT;

CREATE TABLE issues (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    github_repository_id INTEGER NOT NULL REFERENCES github_repositories (id) ON DELETE CASCADE,
    number INTEGER NOT NULL,
    title TEXT NOT NULL,
    updated_at INTEGER,
    UNIQUE (github_repository_id, number)
) STRICT;

CREATE INDEX issues_number ON issues (number);

CREATE INDEX issues_github_repository_id_updated_at ON issues (github_repository_id, updated_at);

CREATE TABLE preferences (
    key TEXT NOT NULL PRIMARY KEY,
    value TEXT NOT NULL
) STRICT, WITHOUT ROWID;
