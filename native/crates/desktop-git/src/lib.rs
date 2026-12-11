mod add;
mod binary_paths;
mod branch;
mod checkout;
mod cherry_pick;
mod commit;
mod config;
mod core;
mod delimiter_parser;
mod diff_check;
mod environment;
mod for_each_ref;
mod git_dir;
mod interpret_trailers;
mod log;
mod merge;
mod paths;
mod progress;
mod rebase;
mod refs;
mod reset;
mod rev_parse;
mod rm;
mod shared_callback;
mod stage;
mod status;
mod status_parser;
mod submodule;
mod update_index;
mod update_ref;

#[cfg(test)]
pub(crate) mod test_support;

pub use add::add_conflicted_file;
pub use binary_paths::get_binary_paths;
pub use branch::{
    BranchTracking, RenameForce, create_branch, delete_local_branch, delete_remote_branch,
    get_branch_names, get_branches_pointed_at, get_merged_branches, rename_branch,
};
pub use checkout::{
    CheckoutOptions, CheckoutProgressCallback, checkout_branch, checkout_commit,
    checkout_conflicted_file, checkout_paths,
};
pub use cherry_pick::is_cherry_pick_head_found;
pub use commit::{CommitFlag, create_commit, create_merge_commit};
pub use config::{
    ConfigScope, add_global_config_value, add_global_config_value_if_missing, add_safe_directory,
    get_boolean_config_value, get_config_value, get_global_config_path, remove_config_value,
    set_config_value,
};
pub use core::{
    authentication::{AUTHENTICATION_ERRORS, env_for_authentication},
    command::{GitCommand, LineListener},
    environment::EnvironmentMap,
    error::{CommandFailure, GitError},
    error_description::description_for_error,
    error_kind::{BadConfigValue, GitErrorKind, parse_bad_config_value},
    execution::{
        BoxFuture, ExecutionEnvironment, ExecutionOutcome, ExecutionRequest, ExecutionSession,
    },
    git::Git,
    installation::GitInstallation,
    output::GitOutput,
};
pub use delimiter_parser::{ForEachRefFormat, LogFormat};
pub use diff_check::get_files_with_conflict_markers;
pub use environment::{
    ProxyResolver, env_for_proxy, env_for_remote_operation, fallback_url_for_proxy_resolve,
    html_url_for_endpoint,
};
pub use for_each_ref::{get_branches, get_branches_differing_from_upstream};
pub use interpret_trailers::{
    TrailerFolding, get_trailer_separator_characters, merge_trailers, parse_raw_unfolded_trailers,
    parse_single_unfolded_trailer, parse_trailers,
};
pub use log::{LogOptions, get_authors, get_commit, get_commits};
pub use merge::{get_merge_base, is_merge_head_set, is_squash_msg_set};
pub use progress::{
    CHECKOUT_STEPS, CLONE_STEPS, FETCH_STEPS, GitProgressEvent, GitProgressInfo, GitProgressParser,
    PULL_STEPS, PUSH_STEPS, ProgressStepWeight, REVERT_STEPS, parse_progress_line,
};
pub use rebase::get_rebase_internal_state;
pub use refs::{format_as_local_ref, get_symbolic_ref};
pub use reset::{GitResetMode, reset, reset_paths, unstage_all};
pub use rev_parse::{
    RepositoryType, get_repository_type, get_upstream_ref_for_ref, get_upstream_remote_name_for_ref,
};
pub use rm::{remove_conflicted_file, unstage_all_files};
pub use stage::stage_manual_conflict_resolution;
pub use status::{UntrackedFiles, get_status, get_status_or_reject};
pub use status_parser::{
    StatusEntry, StatusHeader, StatusItem, map_status, parse_porcelain_status,
};
pub use submodule::{
    FileProtocol, ProgressStepListener, SubmoduleProgress, SubmoduleUpdate,
    update_submodules_after_operation,
};
pub use update_index::stage_files;
pub use update_ref::{RefUpdate, delete_ref, update_ref};
