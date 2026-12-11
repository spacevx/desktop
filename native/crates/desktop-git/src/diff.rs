mod build;
mod changed_files;
mod file;
mod history;
mod image;
mod limits;
mod line_endings;
mod resolution;
mod submodule;
mod working_directory;

#[cfg(test)]
pub(crate) mod tests;

pub use build::{DiffContext, convert_diff};
pub use changed_files::{get_branch_merge_base_changed_files, get_commit_range_changed_files};
pub use file::{ChangedFile, WhitespaceChanges};
pub use history::{
    MergeBaseDiffRequest, get_branch_merge_base_diff, get_commit_diff, get_commit_range_diff,
};
pub use image::{get_blob_image, get_working_directory_image};
pub use resolution::{ResolutionDiff, ResolutionStage, ResolutionTarget, get_resolution_diff};
pub use working_directory::get_working_directory_diff;
