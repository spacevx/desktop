mod accounts;
mod app_state;
mod author_tokens;
mod banner;
mod branch_button;
mod branch_dates;
mod branch_dialogs;
mod branch_groups;
mod branch_operations;
mod branch_popup;
mod changes;
mod changes_filter;
mod changes_labels;
mod cherry_pick;
mod cherry_pick_operations;
mod clone_destination;
mod co_author_provider;
mod co_authors;
mod commit_form;
mod commit_operations;
mod commit_options;
mod commit_popup;
mod commit_requests;
mod commit_rewrite;
mod commit_summary;
mod commit_summary_width;
mod commit_url;
mod compact_number;
mod compare;
mod confirmations;
mod conflicts;
mod credentials;
mod default_directory;
mod diff_expansion;
mod diff_options;
mod diff_rows;
mod diff_view;
mod discard;
mod error;
mod file_selection;
mod foldout;
mod force_push;
mod history;
mod hook_events;
mod image_diff;
mod integrations;
mod line_selection;
mod merge_preview;
mod multi_commit_operation;
mod operation_popup;
mod operations;
mod path_highlights;
mod path_text;
mod popup;
mod push_pull;
mod rebase_operations;
mod rebase_preview;
mod recent_branches;
mod ref_name;
mod relative_time;
mod repositories;
mod repository_creation;
mod repository_groups;
mod repository_paths;
mod repository_state;
mod services;
mod settings;
mod sign_in;
mod snapshot;
mod stash_operations;
mod stash_view;
mod submodule_view;
mod suggested_actions;
mod syntax_highlighting;
mod tags_to_push;
mod terminal_output;
mod terminal_screen;
#[cfg(test)]
mod test_support;
mod tip;
mod worktrees;

pub use accounts::{
    AccountsEnvironment, AccountsStore, BrowserLauncher, CredentialManager, MemorySecureStore,
    SecureStore, SignedInAccounts, account_for_endpoint, delete_generic_credential,
    find_account_for_remote_url, generic_password, generic_username, set_generic_credential,
    set_generic_password, set_generic_username, share_accounts_with_git,
};
pub use app_state::{
    AppState, CloningRepository, CreationStatus, DEFAULT_SIDEBAR_WIDTH, DiscardOrigin,
    FilteredCommitConfirmation,
};
pub use author_tokens::{
    AuthorRemoval, RemovalDirection, added_announcement, next_focus, previous_focus, remove_author,
};
pub use banner::{Banner, BannerDismissal, BannerKind, OperationDescription};
pub use branch_button::{BranchButtonIcon, BranchButtonState, FoldoutAccess, branch_button_state};
pub use branch_dates::{BranchTipDates, load_branch_tip_dates, unique_tips};
pub use branch_dialogs::{
    BranchBase, BranchCreation, MAXIMUM_TAG_NAME_LENGTH, TagNameProblem, branch_base,
    branch_creation, branch_to_checkout_after_delete, can_create_branch, existing_branch_error,
    exists_on_remote, initial_start_point, tag_name_problem,
};
pub use branch_groups::{BranchGroup, BranchGroupKind, group_branches};
pub use branch_operations::{
    BranchDeletion, UpstreamDeletion, create_branch_from, create_tag_to_push, delete_branch,
    delete_tag_to_push, rename_branch_with_stash,
};
pub use branch_popup::{BranchPopup, RemoteBranchPresence, TargetCommit};
pub use changes::{ChangesState, PartialSelections};
pub use changes_filter::{
    ChangesFilterVisibility, FileFilterOption, FileListFilter, FilteredFile, FilteredFiles,
    PathMatch, committed_file_count, filter_files, filtered_include_state,
    is_committing_hidden_file, option_count,
};
pub use changes_labels::{changed_files_counter, changed_files_label};
pub use changes_labels::{filtered_changed_files_label, hidden_changes_link_label};
pub use cherry_pick::{
    CherryPickBanner, CherryPickRequest, CherryPickRetry, CherryPickTargetOrigin, CherryPickUndo,
    can_cherry_pick_onto, cherry_pick_button_text, cherry_pick_conflicts_message,
    cherry_pick_undone_message, commits_noun, create_branch_button_text,
    initial_cherry_pick_progress, progress_position, progress_title, same_branch_tooltip,
    successful_cherry_pick_message, target_branch_dialog_title,
};
pub use cherry_pick_operations::{
    CherryPickBranchOutcome, CherryPickOutcome, CherryPickProgressSender, CherryPickRun,
    CherryPickUndoOutcome, CherryPickUndoRequest, abort_cherry_pick_and_return,
    checkout_and_cherry_pick, clear_cherry_picking_head, continue_cherry_pick_with_progress,
    create_branch_for_cherry_pick, uncommitted_paths, undo_cherry_pick,
};
pub use clone_destination::{
    CloneDestinationProblem, clone_destination_problem, clone_path_for_url,
    clone_path_in_directory, clone_url,
};
pub use co_author_provider::{
    CoAuthorProvider, HistoryAuthorProvider, KnownUserHit, MAXIMUM_HITS, UserHit, co_author_hits,
    co_author_query, login_from_email, resolve_hit,
};
pub use co_authors::{
    Author, KnownAuthor, Removability, RestoredCoAuthors, UnknownAuthor, UnknownCoAuthorsRequest,
    UnknownCoAuthorsTarget, authors_from_git, co_author_trailers, is_github_hosted,
    restore_co_authors, unknown_usernames,
};
pub use commit_form::{
    CommitBlocker, CommitButtonLabel, CommitForm, CommitMode, commit_branch_name,
};
pub use commit_operations::{
    checkout_detached_commit, reset_to_commit, restored_commit_message, revert_commit_changes,
    undo_commit,
};
pub use commit_options::{
    AutomaticPushContext, CommitOptions, EmptyCommit, PushAfterCommit, SignOff,
    branch_to_push_after_commit, commit_flags, load_push_after_commit, push_after_commit_key,
    verify_branch_to_push,
};
pub use commit_popup::{CommitPopup, ForcePushOperation};
pub use commit_requests::{
    CommitLocation, CommitRequestDecision, WorkingDirectory, amend_decision,
    checkout_commit_decision, is_checked_out, one_line, reset_decision, undo_decision,
};
pub use commit_rewrite::{
    CommitDropTarget, DraggedCommits, ForcePushCheck, InsertionSide, KeyboardInsertion,
    KeyboardMotion, ReorderDrop, ReorderPlan, RewriteAvailability, RewriteBanner, RewriteKind,
    SquashMessageRequest, SquashPlan, UndoPoint, auto_scroll_delta, insertion_row,
    last_retained_commit_ref, reorder_drop, squash_drop, squashed_commit_description,
    unique_co_authors,
};
pub use commit_summary::{
    CommitAuthor, MAXIMUM_SUMMARY_LENGTH, WrappedMessage, attribution, avatar_users,
    changed_files_header, commits_in_diff_label, summary_text, unique_authors,
    unpushed_indicator_title, unreachable_commits_label, wrap_commit_message,
};
pub use commit_summary_width::{
    forget_commit_summary_width, remember_commit_summary_width, stored_commit_summary_width,
};
pub use commit_url::{commit_url, view_on_github_label};
pub use compact_number::format_compact_number;
pub use compare::{
    AheadBehindCache, AheadBehindKey, BranchComparison, BranchListVisibility, CompareBranches,
    CompareForm, CompareState, ComparisonMode, compare_placeholder, comparison_merge_message,
    load_branch_ahead_behind, load_comparison, load_comparison_merge_status, update_from_label,
};
pub use confirmations::{
    CommitConfirmations, Confirmation, Confirmations, load_confirmations, save_confirmation,
};
pub use conflicts::{
    CommitConflicts, ConflictKind, ConflictState, ManualResolutions, ResolvedFileSummary,
    commit_conflicts, conflict_count, conflict_count_label, conflicted_files,
    conflicted_files_summary, has_conflicted_files, has_unresolved_conflicts,
    manual_conflict_message, manual_resolution_label, resolution_banner_message,
    resolved_file_summary, resolved_files, unmerged_files,
};
pub use credentials::{
    AccountCredentials, AccountsSlot, ChannelPrompter, CredentialPopup, CredentialServices,
    CredentialSetup, Credentials, GENERIC_USERNAME_KEY_PREFIX, GenericAuthenticationRequest,
    GenericCredentials, KnownRepositories, MemoryVault, PromptReply, SecretVault,
    SignedOutAccounts, SshHostRequest, SshSecretKind, SshSecretRequest, StoredSshSecrets,
    TRAMPOLINE_EXECUTABLE, TrampolineAccounts, USE_EXTERNAL_CREDENTIAL_HELPER_KEY,
    USE_WINDOWS_OPEN_SSH_KEY, WindowsCredentialVault, credential_popup_for_error, file_sha256,
    key_for_endpoint, locate_trampoline, remote_message, ssh_secret_service,
    trampoline_in_directory, vault_target,
};
pub use default_directory::{default_directory, remember_default_directory};
pub use diff_expansion::{
    DiffExpansion, DiffFileContents, ExpansionDirection, expand_text_diff_hunk,
    expand_whole_text_diff, expansion_request, load_diff_file_contents,
    text_diff_with_bottom_dummy_hunk,
};
pub use diff_options::{DiffLayout, DiffOptions, WhitespaceVisibility, load_changes_diff};
pub use diff_rows::{
    ChangeGroup, DiffRow, DiffRowKind, HunkExpansion, HunkHeaderRow, SplitRow, build_diff_rows,
    line_number_digit_count, split_diff_rows,
};
pub use diff_view::{
    ChangesContent, DiffBody, DiffPresentation, DisplayPath, EmptyDiffMessage, LargeDiffs,
    TextDiffRows, status_label,
};
pub use discard::{
    ConfirmationSetting, DiscardMode, DiscardOutcome, DiscardPaths, DiscardRequest, DiscardScope,
    DiscardSelectionRequest, MAXIMUM_LISTED_DISCARD_FILES, NecessaryPaths, RecycleFailure,
    Recycler, absolute_path, discard_changes, discard_paths, discard_selection, necessary_paths,
};
pub use error::{ErrorNotice, StateError};
pub use file_selection::{
    SelectionDirection, SelectionGesture, selection_after_click, selection_after_extension,
};
pub use foldout::Foldout;
pub use force_push::{ForcePushBranchState, ForcePushBranches, force_push_branch_state};
pub use history::{
    COMMIT_BATCH_SIZE, CommitSelection, HistoryBatch, HistoryGeneration, HistoryReload,
    HistoryState, LocalHistory, NextBatch, SelectionChange, is_contiguous, load_commit_batch,
    load_commit_changeset, load_commit_file_diff, load_history, load_local_commits,
    load_next_batch, tip_sha,
};
pub use hook_events::{HookFailedRequest, HookFailureReply, commit_progress_text};
pub use image_diff::{
    DiffImage, IMAGE_DIFF_TYPES, ImageDiffLayout, ImageDiffSettings, ImageSize, MAXIMUM_BLEND_SIDE,
    SizeChange, SizeChangeKind, aspect_fit_size, byte_count, difference_image, format_bytes,
    image_diff_type_at, image_diff_type_index, max_fit_size, size_change,
};
pub use integrations::{
    ArgumentsProblem, CONFIGURE_CUSTOM_EDITOR_LABEL, CustomIntegration, DEFAULT_EDITOR_LABEL,
    DEFAULT_SHELL_LABEL, EditorChoice, EditorError, EditorErrorSuggestion, FoundEditor, FoundShell,
    GitWarning, INSTALL_GIT_URL, INVALID_PATH_MESSAGE, IntegrationPopup, IntegrationPreferences,
    IntegrationSource, Integrations, LaunchTarget, OpenWithSelection, SUGGESTED_EDITOR_NAME,
    SUGGESTED_EDITOR_URL, SelectedEditor, Shell, ShellError, TARGET_PATH_ARGUMENT,
    WINDOWS_EXECUTABLE_EXTENSIONS, arguments_problem, expand_target_path_argument,
    find_editor_or_default, find_shell_or_default, has_target_path_argument,
    is_valid_custom_integration, is_valid_custom_integration_path, open_in_editor_label,
    open_in_shell_label, parse_command_line_arguments, selected_editor_after_detection,
};
pub use line_selection::{
    DiffRangeType, LineDrag, discard_label, group_range_type, is_line_shown_selected,
};
pub use merge_preview::{
    MergePreview, MessagePart, PreviewStatus, can_start_merge, choose_branch_title,
    load_merge_preview,
};
pub use multi_commit_operation::{
    ChooseBranchStep, ConflictResolutionHistory, ConflictsStep, CreateBranchStep,
    MultiCommitOperationKind, MultiCommitOperationState, OperationDetail, OperationStep,
};
pub use operation_popup::{OperationPopup, RetryAction, parse_files_to_be_overwritten};
pub use operations::{
    NetworkOperation, NetworkRequest, ProgressSender, clone_repository, commit_changes,
    load_working_directory_diff, run_network_operation, switch_branch,
};
pub use path_highlights::{PathHighlights, path_highlights};
pub use path_text::{
    PathText, fit_path_text, normalize_path, path_text, truncate_mid, truncate_path,
};
pub use popup::Popup;
pub use push_pull::{
    PushPullButtonState, PushPullDescription, PushPullIcon, PushPullInput, RepositoryHost,
    last_fetched_text, push_pull_button_state,
};
pub use rebase_operations::{
    initial_operation_progress, rebasing_branch_button, warn_about_remote_commits,
};
pub use rebase_preview::{
    RebasePreview, can_start_rebase, load_rebase_preview, rebase_button_tooltip,
    rebase_dialog_title,
};
pub use recent_branches::{RECENT_BRANCHES_LIMIT, select_recent_branches, without_branch};
pub use ref_name::{
    RefNameNotice, has_invalid_ref_characters, ref_name_notice, sanitized_ref_name,
};
pub use relative_time::{RelativeTime, TimeDirection, format_relative, relative_time};
pub use repositories::{
    AddedRepositories, add_repositories, last_selected_repository_id, load_repositories,
    match_existing_repository, remember_selected_repository, remove_repository,
};
pub use repository_creation::{
    CreationDestination, NewRepository, ReadmeChoice, RepositoryCreation, create_repository,
    creation_destination,
};
pub use repository_groups::{
    RepositoryGroup, RepositoryGroupKind, RepositoryListItem, group_repositories,
    repository_display_title, repository_id_of_key,
};
pub use repository_paths::{
    repository_full_path, resolved_path, safe_directory_name, sanitized_repository_name,
    unquoted_path,
};
pub use repository_state::{
    CommitMessage, ForcePushWarning, NetworkActivity, OperationEvent, OverwriteConfirmation,
    RepositoryEvent, RepositorySection, RepositoryState, SelectionConfirmation, StashOperation,
};
pub use services::{Services, Storage};
pub use settings::{
    AccessibilityPreferences, AdvancedPreferences, AppearancePreferences, ApplicationTheme,
    CONFIGURE_CUSTOM_SHELL_LABEL, DATE_FORMATS, DEFAULT_DATE_FORMAT, DEFAULT_NUMBER_FORMAT,
    DEFAULT_TAB_SIZE, DEFAULT_TIME_FORMAT, FormatOption, FormattingPreferences, GitPreferences,
    GitPreferencesError, GitTab, HookPreferences, HookShell, INVALID_GIT_AUTHOR_NAME_MESSAGE,
    IntegrationChoice, NUMBER_FORMATS, NumberFormat, Preferences, PreferencesTab,
    PromptPreferences, Settings, TAB_SIZES, TIME_FORMATS, author_name_problem,
    config_lock_file_path, is_valid_git_author_name, load_git_preferences, save_git_preferences,
};
pub use sign_in::{
    AuthenticationStep, CallbackOutcome, CodeExchange, SignInFlow, SignInState, SignInStore,
    authenticate_with_code,
};
pub use snapshot::{RepositorySnapshot, find_default_branch, find_default_remote, load_snapshot};
pub use stash_operations::{
    CheckoutContext, CheckoutDecision, StrategicCheckout, UncommittedChangesStrategy,
    can_stash_all_changes, checkout_decision, checkout_with_strategy, load_branch_stash,
    load_stashed_file_diff, stash_and_drop_previous_entry, untracked_files,
};
pub use stash_view::{StashFileRequest, StashFiles, StashState};
pub use submodule_view::{
    ShaRole, SubmoduleAccess, SubmoduleDiffModel, SubmoduleItem, SubmoduleItemIcon, SubmoduleSpan,
};
pub use suggested_actions::{RemoteSuggestion, format_count};
pub use syntax_highlighting::{
    DiffSyntax, FileVersion, LineStyle, SyntaxSpan, TokenClass, VersionSyntax, styled_ranges,
};
pub use tags_to_push::{
    add_tag_to_push, clear_tags_to_push, remove_tag_to_push, run_network_operation_with_tags,
    store_tags_to_push, stored_tags_to_push,
};
pub use terminal_output::{TERMINAL_OUTPUT_CAPACITY, TerminalChunk, TerminalOutput};
pub use terminal_screen::{
    TerminalAttribute, TerminalAttributes, TerminalChange, TerminalColor, TerminalLine,
    TerminalPoint, TerminalRun, TerminalScreen, TerminalStyle,
};
pub use tip::Tip;
pub use worktrees::{
    DeferredCheckout, DeleteWorktreeOptions, WorktreeChange, WorktreeDropdown,
    WorktreeDropdownVisibility, WorktreeFailure, WorktreeGroup, WorktreeGroupKind, WorktreePopup,
    WorktreePresence, add_worktree_and_switch, add_worktree_options, can_rename_worktree,
    canonical_mutation_path, current_worktree, delete_worktree_folder, effective_branch_name,
    existing_branch, group_worktrees, is_still_missing, main_and_current, move_worktree_folder,
    renamed_worktree_path, switch_worktree, worktree_dropdown, worktree_tooltip,
};
