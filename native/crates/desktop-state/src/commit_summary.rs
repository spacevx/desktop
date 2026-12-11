use desktop_models::Commit;

pub const MAXIMUM_SUMMARY_LENGTH: usize = 72;
const EMPTY_SUMMARY: &str = "Empty commit message";
const ELLIPSIS: &str = "…";
const PARAGRAPH_BREAK: &str = "\n\n";
const UNPUSHED_COMMIT_TITLE: &str = "This commit has not been pushed to the remote repository";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommitAuthor {
    pub name: String,
    pub email: String,
}

impl CommitAuthor {
    fn new(name: &str, email: &str) -> Self {
        Self {
            name: name.to_owned(),
            email: email.to_owned(),
        }
    }

    pub fn expanded(&self) -> String {
        if self.name.is_empty() {
            self.email.clone()
        } else {
            format!("{} <{}>", self.name, self.email)
        }
    }
}

pub fn avatar_users(commit: &Commit) -> Vec<CommitAuthor> {
    let author = CommitAuthor::new(&commit.author.name, &commit.author.email);
    let co_authors = commit
        .co_authors
        .iter()
        .map(|co_author| CommitAuthor::new(&co_author.name, &co_author.email));
    let committer = CommitAuthor::new(&commit.committer.name, &commit.committer.email);
    let is_committer_co_author = commit.co_authors.iter().any(|co_author| {
        co_author.name == commit.committer.name && co_author.email == commit.committer.email
    });
    let committer =
        (!commit.is_authored_by_committer && !is_committer_co_author).then_some(committer);
    unique_authors(std::iter::once(author).chain(co_authors).chain(committer))
}

pub fn unique_authors(authors: impl IntoIterator<Item = CommitAuthor>) -> Vec<CommitAuthor> {
    let mut unique: Vec<CommitAuthor> = Vec::new();
    for author in authors {
        if !unique.contains(&author) {
            unique.push(author);
        }
    }
    unique
}

pub fn attribution(authors: &[CommitAuthor]) -> String {
    match authors {
        [] => String::new(),
        [only] => only.name.clone(),
        [first, second] => format!("{}, {}", first.name, second.name),
        [_, _, _, ..] => format!("{} people", authors.len()),
    }
}

pub fn summary_text(commit: &Commit) -> &str {
    if commit.summary.is_empty() {
        EMPTY_SUMMARY
    } else {
        &commit.summary
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WrappedMessage {
    pub summary: String,
    pub body: String,
}

pub fn wrap_commit_message(summary: &str, body: &str) -> WrappedMessage {
    let summary = summary.trim_end();
    let body = body.trim_end();
    let Some((cut, _)) = summary.char_indices().nth(MAXIMUM_SUMMARY_LENGTH) else {
        return WrappedMessage {
            summary: summary.to_owned(),
            body: body.to_owned(),
        };
    };
    let (kept, overflow) = summary.split_at(cut);
    let body = if body.is_empty() {
        format!("{ELLIPSIS}{overflow}")
    } else {
        format!("{ELLIPSIS}{overflow}{PARAGRAPH_BREAK}{body}")
    };
    WrappedMessage {
        summary: format!("{kept}{ELLIPSIS}"),
        body,
    }
}

pub fn unpushed_indicator_title(is_local: bool, unpushed_tags: usize) -> Option<String> {
    if is_local {
        return Some(UNPUSHED_COMMIT_TITLE.to_owned());
    }
    match unpushed_tags {
        0 => None,
        1 => Some("This commit has 1 tag to push".to_owned()),
        count => Some(format!("This commit has {count} tags to push")),
    }
}

pub fn changed_files_header(count: usize) -> String {
    let noun = if count == 1 { "file" } else { "files" };
    format!("{count} changed {noun}")
}

pub fn commits_in_diff_label(count: usize) -> String {
    let noun = if count > 1 { "commits" } else { "commit" };
    format!("{count} {noun}")
}

pub fn unreachable_commits_label(count: usize) -> String {
    let noun = if count > 1 { "commits" } else { "commit" };
    format!("{count} unreachable {noun}")
}

#[cfg(test)]
mod tests {
    use desktop_models::{Commit, CommitData, CommitIdentity, CommitSha, Trailer};

    use super::{
        CommitAuthor, attribution, avatar_users, changed_files_header, summary_text,
        unpushed_indicator_title, wrap_commit_message,
    };

    fn identity(name: &str, email: &str) -> CommitIdentity {
        CommitIdentity::parse(&format!("{name} <{email}> 1475670580 +0000")).unwrap()
    }

    fn commit(summary: &str, committer: CommitIdentity, trailers: Vec<Trailer>) -> Commit {
        Commit::from(CommitData {
            sha: CommitSha::new("7cd6640e5b6ca8dbfd0b33d0281ebe702127079c").unwrap(),
            short_sha: "7cd6640".to_owned(),
            summary: summary.to_owned(),
            body: String::new(),
            author: identity("Mona", "mona@example.com"),
            committer,
            parent_shas: Vec::new(),
            trailers,
            tags: Vec::new(),
        })
    }

    fn co_author(value: &str) -> Trailer {
        Trailer {
            token: "Co-authored-by".to_owned(),
            value: value.to_owned(),
        }
    }

    #[test]
    fn lists_the_author_the_co_authors_and_a_distinct_committer() {
        let commit = commit(
            "Fix",
            identity("Hubot", "hubot@example.com"),
            vec![co_author("Octo <octo@example.com>")],
        );
        let names: Vec<String> = avatar_users(&commit).into_iter().map(|a| a.name).collect();
        assert_eq!(names, ["Mona", "Octo", "Hubot"]);
    }

    #[test]
    fn skips_a_committer_who_is_the_author_or_a_co_author() {
        let solo = commit("Fix", identity("Mona", "mona@example.com"), Vec::new());
        assert_eq!(avatar_users(&solo).len(), 1);
        let paired = commit(
            "Fix",
            identity("Octo", "octo@example.com"),
            vec![co_author("Octo <octo@example.com>")],
        );
        assert_eq!(avatar_users(&paired).len(), 2);
    }

    #[test]
    fn attributes_like_github() {
        let author = |name: &str| CommitAuthor {
            name: name.to_owned(),
            email: format!("{name}@example.com"),
        };
        assert_eq!(attribution(&[author("Mona")]), "Mona");
        assert_eq!(
            attribution(&[author("Mona"), author("Hubot")]),
            "Mona, Hubot"
        );
        let three = [author("a"), author("b"), author("c")];
        assert_eq!(attribution(&three), "3 people");
        assert_eq!(author("Mona").expanded(), "Mona <Mona@example.com>");
    }

    #[test]
    fn names_an_empty_summary() {
        let empty = commit("", identity("Mona", "mona@example.com"), Vec::new());
        assert_eq!(summary_text(&empty), "Empty commit message");
    }

    #[test]
    fn wraps_a_long_summary_into_the_body() {
        let long = "a".repeat(80);
        let wrapped = wrap_commit_message(&long, "Details");
        assert_eq!(wrapped.summary, format!("{}…", "a".repeat(72)));
        assert_eq!(wrapped.body, format!("…{}\n\nDetails", "a".repeat(8)));
        let short = wrap_commit_message("Short ", "Body\n");
        assert_eq!(short.summary, "Short");
        assert_eq!(short.body, "Body");
    }

    #[test]
    fn describes_unpushed_commits_and_tags() {
        assert!(
            unpushed_indicator_title(true, 0)
                .unwrap()
                .contains("not been pushed")
        );
        assert_eq!(
            unpushed_indicator_title(false, 2).as_deref(),
            Some("This commit has 2 tags to push")
        );
        assert_eq!(unpushed_indicator_title(false, 0), None);
        assert_eq!(changed_files_header(1), "1 changed file");
        assert_eq!(changed_files_header(3), "3 changed files");
    }
}
