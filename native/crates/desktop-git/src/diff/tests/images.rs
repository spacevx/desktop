use desktop_models::{AppFileStatusDetail, Diff};

use super::support::{base64, status, working_directory_change, working_directory_diff};
use crate::{
    get_blob_image, get_working_directory_image,
    test_support::{block_on, fixture_repository, git},
};

#[test]
fn retrieves_valid_working_directory_image_for_new_file() {
    let repository = fixture_repository("repo-with-image-changes");
    let file = working_directory_change("new-image.png", status(AppFileStatusDetail::New));
    let current = block_on(get_working_directory_image(
        &repository.repository,
        &file.path,
    ))
    .unwrap();

    assert_eq!(current.media_type, "image/png");
    assert!(base64(&current.contents).ends_with("A2HkbLsBYSgAAAABJRU5ErkJggg=="));
    assert_eq!(current.bytes(), current.contents.len());
}

#[test]
fn retrieves_valid_working_directory_image_for_modified_file() {
    let repository = fixture_repository("repo-with-image-changes");
    let file =
        working_directory_change("modified-image.jpg", status(AppFileStatusDetail::Modified));
    let current = block_on(get_working_directory_image(
        &repository.repository,
        &file.path,
    ))
    .unwrap();

    assert_eq!(current.media_type, "image/jpg");
    assert!(base64(&current.contents).ends_with("gdTTb6MClWJ3BU8T8PTtXoB88kFL/9k="));
}

#[test]
fn retrieves_valid_blob_image_for_modified_file() {
    let repository = fixture_repository("repo-with-image-changes");
    let file =
        working_directory_change("modified-image.jpg", status(AppFileStatusDetail::Modified));
    let current = block_on(get_blob_image(
        &git(),
        &repository.repository,
        &file.path,
        "HEAD",
    ))
    .unwrap();

    assert_eq!(current.media_type, "image/jpg");
    assert!(base64(&current.contents).contains("zcabBFNf6G8U1y7QpBYtbOWQivIsDU8T4kYKKTQFg7v/9k="));
}

#[test]
fn retrieves_valid_blob_image_for_deleted_file() {
    let repository = fixture_repository("repo-with-image-changes");
    let file = working_directory_change(
        "new-animated-image.gif",
        status(AppFileStatusDetail::Deleted),
    );
    let previous = block_on(get_blob_image(
        &git(),
        &repository.repository,
        &file.path,
        "HEAD",
    ))
    .unwrap();

    assert_eq!(previous.media_type, "image/gif");
    assert!(
        base64(&previous.contents)
            .ends_with("pSQ0J85QG55rqWbgLdEmOWQJ1MjFS3WWA2slfZxeEAtp3AykkAAA7")
    );
}

#[test]
fn changes_for_images_are_set() {
    let repository = fixture_repository("repo-with-image-changes");
    let file =
        working_directory_change("modified-image.jpg", status(AppFileStatusDetail::Modified));
    let Diff::Image(images) = working_directory_diff(&repository, &file) else {
        panic!("expected an image diff");
    };

    let previous = images.previous.unwrap();
    let current = images.current.unwrap();
    assert_eq!(previous.media_type, "image/jpg");
    assert_eq!(current.media_type, "image/jpg");
    assert_ne!(previous.contents, current.contents);
}

#[test]
fn reads_only_the_side_of_an_image_that_exists() {
    let repository = fixture_repository("repo-with-image-changes");
    let added = working_directory_change("new-image.png", status(AppFileStatusDetail::New));
    let Diff::Image(images) = working_directory_diff(&repository, &added) else {
        panic!("expected an image diff");
    };
    assert!(images.previous.is_none());
    assert!(images.current.is_some());

    let deleted = working_directory_change(
        "new-animated-image.gif",
        status(AppFileStatusDetail::Deleted),
    );
    let Diff::Image(images) = working_directory_diff(&repository, &deleted) else {
        panic!("expected an image diff");
    };
    assert!(images.previous.is_some());
    assert!(images.current.is_none());
}
