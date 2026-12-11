use std::{ffi::OsStr, path::Path};

use desktop_models::{AppFileStatusKind, Image, ImageDiff, Repository};

use crate::{Git, GitError, show::get_blob_contents};

use super::{build::DiffContext, file::ChangedFile};

const IMAGE_FILE_EXTENSIONS: [&str; 8] =
    ["png", "jpg", "jpeg", "gif", "ico", "webp", "bmp", "avif"];
const FALLBACK_MEDIA_TYPE: &str = "text/plain";
const HEAD: &str = "HEAD";

fn extension(path: &str) -> Option<&str> {
    Path::new(path).extension().and_then(OsStr::to_str)
}

pub(super) fn is_image_path(path: &str) -> bool {
    extension(path)
        .is_some_and(|extension| IMAGE_FILE_EXTENSIONS.contains(&extension.to_lowercase().as_str()))
}

fn media_type(path: &str) -> &'static str {
    match extension(path) {
        Some("png") => "image/png",
        Some("jpg" | "jpeg") => "image/jpg",
        Some("gif") => "image/gif",
        Some("ico") => "image/x-icon",
        Some("webp") => "image/webp",
        Some("bmp") => "image/bmp",
        Some("avif") => "image/avif",
        Some("dds") => "image/vnd-ms.dds",
        Some(_) | None => FALLBACK_MEDIA_TYPE,
    }
}

pub async fn get_blob_image(
    git: &Git,
    repository: &Repository,
    path: &str,
    commitish: &str,
) -> Result<Image, GitError> {
    let contents = get_blob_contents(git, repository, commitish, path).await?;
    Ok(Image::new(contents, media_type(path)))
}

pub async fn get_working_directory_image(
    repository: &Repository,
    path: &str,
) -> Result<Image, GitError> {
    let contents = async_fs::read(repository.path.join(path))
        .await
        .map_err(|source| GitError::Io {
            context: "reading the image from the working directory",
            source,
        })?;
    Ok(Image::new(contents, media_type(path)))
}

const fn has_previous_version(kind: AppFileStatusKind) -> bool {
    !matches!(kind, AppFileStatusKind::New | AppFileStatusKind::Untracked)
}

async fn working_directory_image_diff(
    git: &Git,
    repository: &Repository,
    file: ChangedFile<'_>,
) -> Result<ImageDiff, GitError> {
    let kind = file.status().kind();
    if kind == AppFileStatusKind::Conflicted {
        return Ok(ImageDiff::default());
    }
    let mut images = ImageDiff::default();
    if kind != AppFileStatusKind::Deleted {
        images.current = Some(get_working_directory_image(repository, file.path()).await?);
    }
    if has_previous_version(kind) {
        let path = file.old_path_or_default();
        images.previous = Some(get_blob_image(git, repository, path, HEAD).await?);
    }
    Ok(images)
}

async fn committed_image_diff(
    git: &Git,
    repository: &Repository,
    file: ChangedFile<'_>,
    context: &DiffContext<'_>,
) -> Result<ImageDiff, GitError> {
    let kind = file.status().kind();
    let old_path = file.old_path_or_default();
    let mut images = ImageDiff::default();
    if kind != AppFileStatusKind::Deleted {
        let newest = context.newest_commitish;
        images.current = Some(get_blob_image(git, repository, file.path(), newest).await?);
    }
    if has_previous_version(kind) && kind != AppFileStatusKind::Deleted {
        let parent = format!("{}^", context.oldest_commitish);
        images.previous = Some(get_blob_image(git, repository, old_path, &parent).await?);
    }
    if let ChangedFile::Committed(committed) = file
        && kind == AppFileStatusKind::Deleted
    {
        let parent = &committed.parent_commitish;
        images.previous = Some(get_blob_image(git, repository, old_path, parent).await?);
    }
    Ok(images)
}

pub(super) async fn get_image_diff(
    git: &Git,
    repository: &Repository,
    file: ChangedFile<'_>,
    context: &DiffContext<'_>,
) -> Result<ImageDiff, GitError> {
    match file {
        ChangedFile::WorkingDirectory(_) => {
            working_directory_image_diff(git, repository, file).await
        }
        ChangedFile::Plain { .. } | ChangedFile::Committed(_) => {
            committed_image_diff(git, repository, file, context).await
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{is_image_path, media_type};

    #[test]
    fn recognizes_renderable_image_extensions_case_insensitively() {
        for path in [
            "a.png",
            "a.JPG",
            "dir/a.jpeg",
            "a.gif",
            "a.ico",
            "a.WebP",
            "a.bmp",
            "a.avif",
        ] {
            assert!(is_image_path(path), "{path}");
        }
        for path in ["a.dds", "a.docx", "png", ".png", "a.png.txt", "a."] {
            assert!(!is_image_path(path), "{path}");
        }
    }

    #[test]
    fn maps_extensions_to_media_types() {
        assert_eq!(media_type("a.png"), "image/png");
        assert_eq!(media_type("a.jpg"), "image/jpg");
        assert_eq!(media_type("a.jpeg"), "image/jpg");
        assert_eq!(media_type("a.gif"), "image/gif");
        assert_eq!(media_type("a.ico"), "image/x-icon");
        assert_eq!(media_type("a.webp"), "image/webp");
        assert_eq!(media_type("a.bmp"), "image/bmp");
        assert_eq!(media_type("a.avif"), "image/avif");
        assert_eq!(media_type("a.dds"), "image/vnd-ms.dds");
        assert_eq!(media_type("a.PNG"), "text/plain");
        assert_eq!(media_type("a.txt"), "text/plain");
        assert_eq!(media_type("a"), "text/plain");
    }
}
