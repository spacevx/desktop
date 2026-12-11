use std::path::Path;

use desktop_models::{Remote, RemoteName};

use super::{TestRepository, block_on, empty_directory, empty_repository, git};
use crate::{GitCommand, GitOutput};

const DEFAULT_COMMIT_MESSAGE: &str = "commit";

pub(crate) struct RemoteFixture {
    pub(crate) repository: TestRepository,
    pub(crate) upstream: TestRepository,
    pub(crate) remote: Remote,
}

impl TestRepository {
    pub(crate) fn run(&self, arguments: &[&str], success_exit_codes: &[i32]) -> GitOutput {
        let command = GitCommand::new("test", self.path())
            .args(arguments)
            .success_exit_codes(success_exit_codes);
        block_on(git().run(command)).unwrap()
    }

    pub(crate) fn text(&self, arguments: &[&str]) -> String {
        let output = self.git(arguments);
        let text = output.stdout_text();
        let text = text.strip_suffix('\n').unwrap_or(&text);
        text.strip_suffix('\r').unwrap_or(text).to_owned()
    }

    pub(crate) fn tip(&self) -> String {
        self.text(&["rev-parse", "--verify", "HEAD"])
    }

    pub(crate) fn sha_of(&self, reference: &str) -> String {
        self.text(&["rev-parse", "--verify", &format!("{reference}^{{commit}}")])
    }

    pub(crate) fn parents_of_tip(&self) -> Vec<String> {
        self.text(&["log", "-1", "--format=%P", "HEAD"])
            .split_whitespace()
            .map(str::to_owned)
            .collect()
    }

    pub(crate) fn path_text(&self) -> String {
        self.path().to_string_lossy().into_owned()
    }
}

pub(crate) fn make_commit(repository: &TestRepository, entries: &[(&str, &str)], message: &str) {
    for (path, contents) in entries {
        repository.write(path, contents);
        repository.git(&["add", path]);
    }
    let message = if message.is_empty() {
        DEFAULT_COMMIT_MESSAGE
    } else {
        message
    };
    repository.git(&["commit", "-m", message]);
}

pub(crate) fn clone_repository(source: &TestRepository) -> TestRepository {
    let clone = empty_directory();
    clone.git(&["clone", &source.path_text(), "--", &clone.path_text()]);
    clone
}

pub(crate) fn switch_to(repository: &TestRepository, branch: &str) {
    let lookup = repository.run(&["rev-parse", "--verify", branch], &[0, 128]);
    if lookup.exit_code == 0 {
        repository.git(&["checkout", branch]);
    } else {
        repository.git(&["checkout", "-b", branch]);
    }
}

pub(crate) fn remote_named(name: &str, url: &str) -> Remote {
    Remote {
        name: RemoteName::new(name).unwrap(),
        url: url.to_owned(),
    }
}

pub(crate) fn setup_remote(name: &str) -> RemoteFixture {
    let upstream = empty_repository();
    make_commit(&upstream, &[("README.md", "initial")], "");
    let repository = clone_repository(&upstream);
    if name != "origin" {
        let section = format!("remote.{name}");
        let refspec = format!("+refs/heads/*:refs/remotes/{name}/*");
        repository.git(&["config", "--rename-section", "remote.origin", &section]);
        repository.git(&["config", "branch.master.remote", name]);
        repository.git(&["config", &format!("{section}.fetch"), &refspec]);
        repository.git(&["fetch", "--", name]);
    }
    make_commit(&upstream, &[("README.md", "updated")], "");
    let remote = remote_named(name, &upstream.path_text());
    RemoteFixture {
        repository,
        upstream,
        remote,
    }
}

pub(crate) fn git_text_in(path: &Path, arguments: &[&str]) -> String {
    let command = GitCommand::new("test", path).args(arguments);
    let output = block_on(git().run(command)).unwrap();
    output.stdout_text().trim_end().to_owned()
}
