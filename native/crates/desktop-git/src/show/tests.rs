use std::fs;

use super::{
    get_blob_contents, get_partial_blob_contents, get_partial_blob_contents_catch_path_not_in_ref,
};
use crate::{
    GitError,
    diff::tests::support::{History, setup_history, update_remote_ref},
    test_support::{TestRepository, block_on, git},
};

const DEREFERENCING_REVISIONS: [&str; 3] =
    ["--remote/base", "--remote/main~2", "--remote/base^{tree}"];
const MISSING_REVISIONS: [&str; 2] = ["--remote/missing", "missing-ref"];
const READ_LIMIT: usize = 1024;

#[derive(Clone, Copy)]
enum Reader {
    Partial,
    CatchPathNotInRef,
}

impl Reader {
    fn read(
        self,
        repository: &TestRepository,
        revision: &str,
        path: &str,
        length: usize,
    ) -> Result<Option<Vec<u8>>, GitError> {
        let target = &repository.repository;
        match self {
            Self::Partial => block_on(get_partial_blob_contents(
                &git(),
                target,
                revision,
                path,
                length,
            )),
            Self::CatchPathNotInRef => block_on(get_partial_blob_contents_catch_path_not_in_ref(
                &git(),
                target,
                revision,
                path,
                length,
            )),
        }
    }
}

fn blob(repository: &TestRepository, revision: &str, path: &str) -> Result<Vec<u8>, GitError> {
    block_on(get_blob_contents(
        &git(),
        &repository.repository,
        revision,
        path,
    ))
}

fn commit_binary_file(repository: &TestRepository, path: &str, contents: &[u8], reference: &str) {
    fs::write(repository.path().join(path), contents).unwrap();
    repository.git(&["add", path]);
    repository.git(&["commit", "-m", "commit"]);
    update_remote_ref(repository, reference, "HEAD");
}

#[test]
fn partial_blob_readers_read_leading_dash_refs_and_preserve_missing_path_handling() {
    let History {
        repository, base, ..
    } = setup_history();
    for reader in [Reader::Partial, Reader::CatchPathNotInRef] {
        let read = |revision, path| reader.read(&repository, revision, path, READ_LIMIT);
        assert_eq!(
            read("--remote/base", "file.txt").unwrap().as_deref(),
            Some(b"base\n".as_slice())
        );
        assert_eq!(read(&base, "other.txt").unwrap(), None);
        for revision in DEREFERENCING_REVISIONS {
            assert_eq!(
                read(revision, "file.txt").unwrap().as_deref(),
                Some(b"base\n".as_slice())
            );
            assert_eq!(read(revision, "other.txt").unwrap(), None);
        }
        for revision in MISSING_REVISIONS {
            let error = read(revision, "other.txt").unwrap_err();
            assert!(matches!(error, GitError::Command(_)), "{revision}");
        }
    }
}

#[test]
fn partial_blob_reader_returns_at_most_the_requested_length() {
    let History { repository, .. } = setup_history();
    let contents: Vec<u8> = [0, 255, 128, 10]
        .into_iter()
        .cycle()
        .take(1024 * 1024)
        .collect();
    commit_binary_file(&repository, "large.bin", &contents, "large");

    let partial = Reader::Partial
        .read(&repository, "--remote/large", "large.bin", 8)
        .unwrap()
        .unwrap();
    assert_eq!(partial, &contents[..8]);
    let whole = Reader::Partial
        .read(&repository, "--remote/large", "large.bin", usize::MAX)
        .unwrap()
        .unwrap();
    assert_eq!(whole, contents);
}

#[test]
fn blob_contents_reads_exact_binary_contents_from_leading_dash_refs() {
    let History { repository, .. } = setup_history();
    let contents = [0, 255, 13, 10, 128];
    commit_binary_file(&repository, "binary file.bin", &contents, "blob");

    assert_eq!(
        blob(&repository, "--remote/blob", "binary file.bin").unwrap(),
        contents
    );
    assert_eq!(
        blob(&repository, "--remote/base", "file.txt").unwrap(),
        b"base\n"
    );
    for revision in DEREFERENCING_REVISIONS {
        assert_eq!(blob(&repository, revision, "file.txt").unwrap(), b"base\n");
        let error = blob(&repository, revision, "other.txt").unwrap_err();
        let message = error.to_string();
        assert!(
            message.contains("path 'other.txt' exists on disk, but not in"),
            "{message}"
        );
    }
    for revision in MISSING_REVISIONS {
        let error = blob(&repository, revision, "other.txt").unwrap_err();
        assert!(matches!(error, GitError::Command(_)), "{revision}");
    }
}
