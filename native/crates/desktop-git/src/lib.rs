mod add;
mod apply;
mod binary_paths;
mod branch;
mod changeset;
mod checkout;
mod checkout_index;
mod cherry_pick;
mod clone;
mod commit;
mod config;
mod core;
mod default_branch;
mod delimiter_parser;
mod diff;
mod diff_check;
mod diff_index;
mod diff_parser;
mod environment;
mod fetch;
mod for_each_ref;
mod format_commit_message;
mod git_dir;
mod history_authors;
mod hooks;
mod init;
mod interactive_rebase;
mod interpret_trailers;
mod log;
mod merge;
mod merge_tree;
mod patch_formatter;
mod paths;
mod progress;
mod pull;
mod push;
mod rebase;
mod reflog;
mod refs;
mod remote;
mod remote_parsing;
mod reorder;
mod reset;
mod rev_list;
mod rev_parse;
mod revert;
mod rm;
mod shared_callback;
mod show;
mod squash;
mod stage;
mod stash;
mod status;
mod status_parser;
mod submodule;
mod tag;
mod trampoline;
mod transfer_progress;
mod update_index;
mod update_ref;
mod var;
mod worktree;

#[cfg(test)]
pub(crate) mod test_support;

pub use add::add_conflicted_file;
pub use apply::{apply_patch_to_index, discard_changes_from_selection};
pub use binary_paths::get_binary_paths;
pub use branch::{
    BranchTracking, RenameForce, create_branch, delete_local_branch, delete_remote_branch,
    get_branch_names, get_branches_pointed_at, get_merged_branches, rename_branch,
};
pub use changeset::{ChangesetData, get_changed_files, parse_raw_log_with_numstat};
pub use checkout::{
    CheckoutOptions, CheckoutProgressCallback, checkout_branch, checkout_commit,
    checkout_conflicted_file, checkout_paths,
};
pub use checkout_index::checkout_index;
pub use cherry_pick::{
    CherryPickProgressCallback, CherryPickResult, CherryPickSnapshot, abort_cherry_pick,
    cherry_pick, continue_cherry_pick, get_cherry_pick_snapshot, is_cherry_pick_head_found,
};
pub use clone::{CloneProgressCallback, clone};
pub use commit::{
    CommitFlag, CommitRequest, create_commit, create_commit_with_hooks, create_merge_commit,
};
pub use config::{
    ConfigScope, add_global_config_value, add_global_config_value_if_missing, add_safe_directory,
    get_boolean_config_value, get_config_value, get_global_config_path, remove_config_value,
    set_config_value,
};
pub use core::{
    authentication::{AUTHENTICATION_ERRORS, env_for_authentication},
    command::{GitCommand, LineListener, OutputListener},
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
pub use default_branch::{get_default_branch, set_default_branch};
pub use delimiter_parser::{ForEachRefFormat, LogFormat};
pub use diff::{
    ChangedFile, DiffContext, MergeBaseDiffRequest, WhitespaceChanges, convert_diff,
    get_blob_image, get_branch_merge_base_changed_files, get_branch_merge_base_diff,
    get_commit_diff, get_commit_range_changed_files, get_commit_range_diff,
    get_working_directory_diff, get_working_directory_image,
};
pub use diff_check::get_files_with_conflict_markers;
pub use diff_index::{IndexStatus, NULL_TREE_SHA, NoRenameIndexStatus, get_index_changes};
pub use diff_parser::{is_hidden_bidi_character, parse_diff};
pub use environment::{
    ProxyResolver, env_for_proxy, env_for_remote_operation, fallback_url_for_proxy_resolve,
    html_url_for_endpoint,
};
pub use fetch::{FetchProgressCallback, TaskOrigin, fast_forward_branches, fetch, fetch_refspec};
pub use for_each_ref::{get_branches, get_branches_differing_from_upstream};
pub use format_commit_message::format_commit_message;
pub use history_authors::get_history_authors;
pub use hooks::{
    HookCallbacks, HookEnvironmentOptions, HookFailure, HookFailureHandler, HookFailureResolution,
    HookInterception, HookProgress, HookProgressListener, HookStatus, get_repository_hooks,
    run_with_hooks,
};
pub use init::init_git_repository;
pub use interactive_rebase::{
    InteractiveRebaseAction, InteractiveRebaseOptions, InteractiveRebaseResult,
    abort_interactive_rebase, continue_interactive_rebase, rebase_interactive,
};
pub use interpret_trailers::{
    TrailerFolding, get_trailer_separator_characters, merge_trailers, parse_raw_unfolded_trailers,
    parse_single_unfolded_trailer, parse_trailers,
};
pub use log::{LogOptions, get_authors, get_commit, get_commits};
pub use merge::{
    MergeMethod, MergeResult, abort_merge, get_merge_base, is_merge_head_set, is_squash_msg_set,
    merge,
};
pub use merge_tree::{MergeTreeResult, determine_mergeability};
pub use patch_formatter::{format_patch, format_patch_to_discard_changes};
pub use progress::{
    CHECKOUT_STEPS, CLONE_STEPS, FETCH_STEPS, GitProgressEvent, GitProgressInfo, GitProgressParser,
    PULL_STEPS, PUSH_STEPS, ProgressStepWeight, REVERT_STEPS, parse_progress_line,
};
pub use pull::{HookVerification, PullOptions, PullProgressCallback, pull};
pub use push::{ForcePush, PushOptions, PushProgressCallback, PushTarget, push};
pub use rebase::{
    REBASE_BACKEND_ARGUMENTS, RebaseProgressCallback, RebaseResult, RebaseSnapshot, abort_rebase,
    continue_rebase, format_rebase_value, get_rebase_internal_state, get_rebase_snapshot,
    multi_commit_progress, rebase,
};
pub use reflog::{get_branch_checkouts, get_recent_branches};
pub use refs::{format_as_local_ref, get_symbolic_ref};
pub use remote::{
    add_remote, get_remote_head, get_remote_url, get_remotes, remove_remote, set_remote_url,
    update_remote_head,
};
pub use remote_parsing::{
    GitProtocol, GitRemoteUrl, RepositoryIdentifier, parse_remote, parse_repository_identifier,
    sanitize_clone_name,
};
pub use reorder::{ReorderRequest, reorder, reorder_todo};
pub use reset::{GitResetMode, reset, reset_paths, unstage_all};
pub use rev_list::{
    do_merge_commits_exist_after_commit, get_ahead_behind, get_branch_ahead_behind,
    get_commits_between_commits, get_commits_in_range, rev_range, rev_range_inclusive,
    rev_symmetric_difference,
};
pub use rev_parse::{
    RepositoryType, get_repository_type, get_upstream_ref_for_ref, get_upstream_remote_name_for_ref,
};
pub use revert::revert_commit;
pub use rm::{remove_conflicted_file, unstage_all_files};
pub use show::{
    get_blob_contents, get_partial_blob_contents, get_partial_blob_contents_catch_path_not_in_ref,
};
pub use squash::{SquashRequest, squash, squash_todo};
pub use stage::stage_manual_conflict_resolution;
pub use stash::{
    DESKTOP_STASH_ENTRY_MARKER, StashEntry, StashResult, create_desktop_stash_entry,
    create_desktop_stash_message, drop_desktop_stash_entry,
    get_last_desktop_stash_entry_for_branch, get_stashed_files, get_stashes, move_stash_entry,
    pop_stash_entry,
};
pub use status::{UntrackedFiles, get_status, get_status_or_reject};
pub use status_parser::{
    StatusEntry, StatusHeader, StatusItem, map_status, parse_porcelain_status,
};
pub use submodule::{
    FileProtocol, ProgressStepListener, SubmoduleEntry, SubmoduleProgress, SubmoduleUpdate,
    list_submodules, reset_submodule_paths, update_submodules_after_operation,
};
pub use tag::{create_tag, delete_tag, fetch_tags_to_push, get_all_tags};
pub use trampoline::{
    accounts::{
        AccountStore, CredentialLease, GitAccount, LeaseError, LeasedAccount, is_same_account,
    },
    askpass::{AskpassPrompt, SshHostPrompt},
    askpass_handler::AskpassHandler,
    command::{TrampolineCommand, TrampolineCommandHandler, TrampolineCommandIdentifier},
    credential::Credential,
    credential_helper::{
        CredentialHelperHandler, CredentialHelperStores, CredentialOutcome,
        CredentialOutcomeListener,
    },
    credential_store::CredentialStore,
    endpoint::url_without_credentials,
    environment::{
        CREDENTIAL_HELPER_ARGUMENT, SshClient, TrampolineEnvironment, TrampolineEnvironmentOptions,
        git_user_agent, is_windows_open_ssh_available,
    },
    error::{TrampolineError, TrampolineRequestError},
    external::ExternalCredentialHelper,
    parser::{TrampolineCommandParser, TrampolineLimits},
    prompter::{HostTrust, Prompter, SecretResponse, SecretRetention},
    server::TrampolineServer,
    ssh_secrets::{SshSecretKey, SshSecretStore},
    tokens::{RevokedToken, TokenContext, TrampolineToken, TrampolineTokens},
};
pub use update_index::stage_files;
pub use update_ref::{RefUpdate, delete_ref, update_ref};
pub use var::get_author_identity;
pub use worktree::{
    AddWorktreeOptions, WorktreeRemoval, add_worktree, find_main_worktree_path, list_worktrees,
    list_worktrees_from_git_dir, move_worktree, parse_worktree_porcelain_output, remove_worktree,
    resolve_main_worktree_path,
};
