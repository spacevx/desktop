mod local;
mod remote;

use desktop_models::{Branch, BranchName};

use crate::{
    get_branches, get_symbolic_ref,
    test_support::{TestRepository, block_on, git},
};

fn name(text: &str) -> BranchName {
    BranchName::new(text).unwrap()
}

fn branches_at(repository: &TestRepository, reference: &str) -> Vec<Branch> {
    block_on(get_branches(&git(), &repository.repository, &[reference])).unwrap()
}

fn local_branch(repository: &TestRepository, branch_name: &str) -> Branch {
    let reference = format!("refs/heads/{branch_name}");
    branches_at(repository, &reference).remove(0)
}

fn current_branch(repository: &TestRepository) -> Branch {
    let head = block_on(get_symbolic_ref(&git(), &repository.repository, "HEAD"))
        .unwrap()
        .unwrap();
    branches_at(repository, &head).remove(0)
}
