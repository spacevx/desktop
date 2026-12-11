use crate::{CommitIdentity, CommitSha, GitAuthor};

const CO_AUTHORED_BY_TOKEN: &str = "co-authored-by";

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Trailer {
    pub token: String,
    pub value: String,
}

impl Trailer {
    pub fn is_co_authored_by(&self) -> bool {
        self.token.eq_ignore_ascii_case(CO_AUTHORED_BY_TOKEN)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CommitContext {
    pub summary: String,
    pub description: Option<String>,
    pub is_amend: bool,
    pub trailers: Vec<Trailer>,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct CommitOneLine {
    pub sha: CommitSha,
    pub summary: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommitData {
    pub sha: CommitSha,
    pub short_sha: String,
    pub summary: String,
    pub body: String,
    pub author: CommitIdentity,
    pub committer: CommitIdentity,
    pub parent_shas: Vec<CommitSha>,
    pub trailers: Vec<Trailer>,
    pub tags: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Commit {
    pub sha: CommitSha,
    pub short_sha: String,
    pub summary: String,
    pub body: String,
    pub author: CommitIdentity,
    pub committer: CommitIdentity,
    pub parent_shas: Vec<CommitSha>,
    pub trailers: Vec<Trailer>,
    pub tags: Vec<String>,
    pub co_authors: Vec<GitAuthor>,
    pub body_without_co_authors: String,
    pub is_authored_by_committer: bool,
}

impl Commit {
    pub fn is_merge_commit(&self) -> bool {
        self.parent_shas.len() > 1
    }
}

impl From<CommitData> for Commit {
    fn from(data: CommitData) -> Self {
        let co_authors = data
            .trailers
            .iter()
            .filter(|trailer| trailer.is_co_authored_by())
            .filter_map(|trailer| GitAuthor::parse(&trailer.value))
            .collect();
        let body_without_co_authors = data
            .trailers
            .iter()
            .filter(|trailer| trailer.is_co_authored_by())
            .fold(data.body.clone(), |body, trailer| {
                body.replacen(&format!("{}: {}", trailer.token, trailer.value), "", 1)
            });
        let is_authored_by_committer =
            data.author.name == data.committer.name && data.author.email == data.committer.email;
        Self {
            sha: data.sha,
            short_sha: data.short_sha,
            summary: data.summary,
            body: data.body,
            author: data.author,
            committer: data.committer,
            parent_shas: data.parent_shas,
            trailers: data.trailers,
            tags: data.tags,
            co_authors,
            body_without_co_authors,
            is_authored_by_committer,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Commit, CommitData, Trailer};
    use crate::{CommitIdentity, CommitSha};

    fn data(trailers: Vec<Trailer>, body: &str) -> CommitData {
        let identity = CommitIdentity::parse("Mona <mona@github.com> 1475670580 +0000").unwrap();
        CommitData {
            sha: CommitSha::new("7cd6640e5b6ca8dbfd0b33d0281ebe702127079c").unwrap(),
            short_sha: "7cd6640".to_owned(),
            summary: "Summary".to_owned(),
            body: body.to_owned(),
            author: identity.clone(),
            committer: identity,
            parent_shas: Vec::new(),
            trailers,
            tags: Vec::new(),
        }
    }

    #[test]
    fn extracts_co_authors_and_trims_them_from_the_body() {
        let trailer = Trailer {
            token: "Co-Authored-By".to_owned(),
            value: "Hubot <hubot@github.com>".to_owned(),
        };
        let body = "Details\n\nCo-Authored-By: Hubot <hubot@github.com>";
        let commit = Commit::from(data(vec![trailer], body));
        assert_eq!(commit.co_authors.len(), 1);
        assert_eq!(commit.co_authors[0].name, "Hubot");
        assert_eq!(commit.body_without_co_authors, "Details\n\n");
        assert!(commit.is_authored_by_committer);
        assert!(!commit.is_merge_commit());
    }
}
