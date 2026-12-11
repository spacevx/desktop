mod diff_data;
mod diff_line;
mod image;
mod image_diff;
mod raw_diff;

pub use diff_data::{
    Diff, DiffType, ImageDiff, LineEnding, LineEndingsChange, MAXIMUM_DIFF_STRING_SIZE,
    SubmoduleDiff, TextDiff, parse_line_ending_text,
};
pub use diff_line::{DiffLine, DiffLineType};
pub use image::Image;
pub use image_diff::ImageDiffType;
pub use raw_diff::{
    DEFAULT_DIFF_EXPANSION_STEP, DiffHunk, DiffHunkExpansionType, DiffHunkHeader, RawDiff,
    hunk_header_expansion_type, largest_line_number,
};
