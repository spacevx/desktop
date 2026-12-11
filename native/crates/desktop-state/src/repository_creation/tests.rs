use std::{
    fs,
    path::{Path, PathBuf},
};

use desktop_git::{Git, GitCommand};
use futures_lite::future::block_on;
use tempfile::TempDir;

use super::{
    CreationDestination, NewRepository, ReadmeChoice, RepositoryCreation, create_repository,
    creation_destination,
};
use crate::{StateError, test_support::TestRepository};

struct Workspace {
    git: Git,
    root: PathBuf,
    _configured: TestRepository,
    _directory: TempDir,
}

impl Workspace {
    fn new() -> Self {
        let configured = TestRepository::empty();
        let directory = tempfile::tempdir().unwrap();
        Self {
            git: configured.git.clone(),
            root: dunce::canonicalize(directory.path()).unwrap(),
            _configured: configured,
            _directory: directory,
        }
    }

    fn request(&self, name: &str, description: &str, readme: ReadmeChoice) -> NewRepository {
        NewRepository {
            path: self.root.join(name),
            name: name.to_owned(),
            description: description.to_owned(),
            readme,
        }
    }

    fn create(&self, new: &NewRepository) -> Result<RepositoryCreation, StateError> {
        block_on(create_repository(&self.git, new))
    }

    fn create_without_warnings(&self, new: &NewRepository) {
        match self.create(new).unwrap() {
            RepositoryCreation::Created { warnings } => assert!(warnings.is_empty()),
            RepositoryCreation::DirectoryNotWritable => panic!("the directory is writable"),
        }
    }

    fn git(&self, path: &Path, arguments: &[&str]) -> String {
        let command = GitCommand::new("test", path).args(arguments);
        let output = block_on(self.git.run(command)).unwrap();
        output.stdout_text().trim().to_owned()
    }
}

fn read(path: &Path, name: &str) -> String {
    fs::read_to_string(path.join(name)).unwrap()
}

#[test]
fn creates_the_directory_and_commits_the_git_attributes() {
    let workspace = Workspace::new();
    let new = workspace.request("nested/desktop", "", ReadmeChoice::Skip);

    workspace.create_without_warnings(&new);

    assert!(new.path.join(".git").is_dir());
    assert!(!new.path.join("README.md").exists());
    assert_eq!(
        read(&new.path, ".gitattributes"),
        "# Auto detect text files and perform LF normalization\n* text=auto\n"
    );
    assert_eq!(
        workspace.git(&new.path, &["log", "--format=%s"]),
        "Initial commit"
    );
    assert_eq!(workspace.git(&new.path, &["ls-files"]), ".gitattributes");
    assert_eq!(workspace.git(&new.path, &["status", "--porcelain"]), "");
}

#[test]
fn writes_the_readme_with_the_name_and_the_description() {
    let workspace = Workspace::new();
    let new = workspace.request("desktop", "A native client", ReadmeChoice::Create);

    workspace.create_without_warnings(&new);

    assert_eq!(read(&new.path, "README.md"), "# desktop\nA native client\n");
    assert_eq!(read(&new.path, ".git/description"), "A native client");
    assert_eq!(
        workspace.git(&new.path, &["ls-files"]),
        ".gitattributes\nREADME.md"
    );
}

#[test]
fn writes_a_readme_without_a_description() {
    let workspace = Workspace::new();
    let new = workspace.request("desktop", "", ReadmeChoice::Create);

    workspace.create_without_warnings(&new);

    assert_eq!(read(&new.path, "README.md"), "# desktop\n\n");
}

#[test]
fn commits_the_files_already_in_the_directory() {
    let workspace = Workspace::new();
    let new = workspace.request("existing", "", ReadmeChoice::Skip);
    fs::create_dir_all(new.path.join("src")).unwrap();
    fs::write(new.path.join("src/main.rs"), "fn main() {}\n").unwrap();
    fs::write(new.path.join(".gitattributes"), "* text=auto eol=lf\n").unwrap();

    workspace.create_without_warnings(&new);

    assert_eq!(read(&new.path, ".gitattributes"), "* text=auto eol=lf\n");
    assert_eq!(
        workspace.git(&new.path, &["ls-files"]),
        ".gitattributes\nsrc/main.rs"
    );
    assert_eq!(
        workspace.git(&new.path, &["rev-list", "--count", "HEAD"]),
        "1"
    );
}

#[test]
fn fails_when_the_directory_cannot_be_created() {
    let workspace = Workspace::new();
    fs::write(workspace.root.join("occupied"), "a file").unwrap();
    let new = workspace.request("occupied/desktop", "", ReadmeChoice::Skip);

    let error = workspace.create(&new).unwrap_err();

    assert!(
        error
            .to_string()
            .starts_with("Could not create the directory")
    );
}

#[test]
fn tells_a_free_directory_from_a_repository_and_its_subfolders() {
    let workspace = Workspace::new();
    let new = workspace.request("desktop", "", ReadmeChoice::Skip);
    let destination = |path: &Path| block_on(creation_destination(&workspace.git, path));

    assert_eq!(destination(&new.path), CreationDestination::Free);

    workspace.create_without_warnings(&new);
    fs::create_dir_all(new.path.join("docs")).unwrap();
    let differently_cased = PathBuf::from(new.path.to_string_lossy().to_uppercase());

    assert_eq!(destination(&new.path), CreationDestination::Repository);
    assert_eq!(
        destination(&differently_cased),
        CreationDestination::Repository
    );
    assert_eq!(
        destination(&new.path.join("docs")),
        CreationDestination::SubfolderOfRepository
    );
    assert_eq!(
        destination(&new.path.join("missing")),
        CreationDestination::Free
    );
    assert_eq!(destination(&workspace.root), CreationDestination::Free);
}

#[test]
fn treats_a_bare_repository_as_a_repository() {
    let workspace = Workspace::new();
    let bare = workspace.root.join("bare.git");
    fs::create_dir_all(&bare).unwrap();
    workspace.git(&bare, &["init", "--bare"]);

    let destination = block_on(creation_destination(&workspace.git, &bare));

    assert_eq!(destination, CreationDestination::Repository);
}
