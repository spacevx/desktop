use std::{
    fs,
    io::Cursor,
    path::{Path, PathBuf},
};

use anyhow::Result;
use desktop_git::Git;
use image::{DynamicImage, ImageFormat, Rgb, RgbImage, Rgba, RgbaImage};

use super::{Builder, builder};

const LOGO_SVG: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"16\" height=\"16\">\n  <circle cx=\"8\" cy=\"8\" r=\"6\" fill=\"#0366d6\"/>\n</svg>\n";
const LOGO_SVG_CHANGED: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"16\" height=\"16\">\n  <circle cx=\"8\" cy=\"8\" r=\"7\" fill=\"#28a745\"/>\n</svg>\n";
const AVIF_HEADER: [u8; 12] = [
    0, 0, 0, 0x1c, b'f', b't', b'y', b'p', b'a', b'v', b'i', b'f',
];
const ALLOW_FILE_PROTOCOL: [&str; 2] = ["-c", "protocol.file.allow=always"];

fn encoded(image: &DynamicImage, format: ImageFormat) -> Result<Vec<u8>> {
    let mut bytes = Cursor::new(Vec::new());
    image.write_to(&mut bytes, format)?;
    Ok(bytes.into_inner())
}

fn is_inside_circle(x: u32, y: u32, center: (u32, u32), radius: u32) -> bool {
    let dx = i64::from(x) - i64::from(center.0);
    let dy = i64::from(y) - i64::from(center.1);
    dx * dx + dy * dy <= i64::from(radius * radius)
}

fn octocat_before() -> Result<Vec<u8>> {
    let image = RgbaImage::from_fn(120, 80, |x, y| {
        if is_inside_circle(x, y, (60, 40), 28) {
            Rgba([255, 255, 255, 255])
        } else {
            Rgba([3, 102, 214, 255])
        }
    });
    encoded(&DynamicImage::ImageRgba8(image), ImageFormat::Png)
}

fn octocat_after() -> Result<Vec<u8>> {
    let image = RgbaImage::from_fn(160, 120, |x, y| {
        if is_inside_circle(x, y, (90, 60), 40) {
            Rgba([255, 255, 255, 255])
        } else if x < 40 && y < 40 {
            Rgba([0, 0, 0, 0])
        } else {
            Rgba([40, 167, 69, 255])
        }
    });
    encoded(&DynamicImage::ImageRgba8(image), ImageFormat::Png)
}

fn square(size: u32, color: [u8; 4]) -> Result<Vec<u8>> {
    let image = RgbaImage::from_fn(size, size, |x, y| {
        if (x / 8 + y / 8) % 2 == 0 {
            Rgba(color)
        } else {
            Rgba([color[0] / 2, color[1] / 2, color[2] / 2, color[3]])
        }
    });
    encoded(&DynamicImage::ImageRgba8(image), ImageFormat::Png)
}

fn photo(shift: u8) -> Result<Vec<u8>> {
    let image = RgbImage::from_fn(200, 120, |x, y| {
        let red = u8::try_from(x * 255 / 200).unwrap_or(u8::MAX);
        let green = u8::try_from(y * 255 / 120).unwrap_or(u8::MAX);
        Rgb([red.wrapping_add(shift), green, 160_u8.wrapping_sub(shift)])
    });
    encoded(&DynamicImage::ImageRgb8(image), ImageFormat::Jpeg)
}

fn library<'a>(git: &'a Git, root: &Path) -> Result<Builder<'a>> {
    let library = builder(git, root, "image-library", &[])?;
    library.write("README.md", "# Library\n")?;
    library.commit("Start the library")?;
    Ok(library)
}

fn commit_images(work: &Builder<'_>, library: &Builder<'_>) -> Result<()> {
    work.write("images/octocat.png", octocat_before()?)?;
    work.write("images/removed.png", square(64, [215, 58, 73, 255])?)?;
    work.write("images/photo.jpg", photo(0)?)?;
    work.write("images/logo.svg", LOGO_SVG)?;
    let url = library.path.to_string_lossy().into_owned();
    let add = [
        &ALLOW_FILE_PROTOCOL[..],
        &["submodule", "add", &url, "vendor/library"],
    ]
    .concat();
    work.run(&add)?;
    work.commit("Add the images")
}

fn change_images(work: &Builder<'_>) -> Result<()> {
    work.write("images/octocat.png", octocat_after()?)?;
    work.write("images/new.png", square(96, [111, 66, 193, 255])?)?;
    work.write("images/photo.jpg", photo(70)?)?;
    work.write("images/logo.svg", LOGO_SVG_CHANGED)?;
    work.write("images/unsupported.avif", AVIF_HEADER)?;
    fs::remove_file(work.path.join("images/removed.png"))?;
    let submodule = Builder {
        git: work.git,
        path: work.path.join("vendor/library"),
    };
    submodule.write("CHANGELOG.md", "# Changelog\n")?;
    submodule.commit("Add a changelog")?;
    submodule.write("notes.txt", "An untracked note.\n")
}

pub(super) fn repositories(git: &Git, root: &Path) -> Result<Vec<PathBuf>> {
    let library = library(git, root)?;
    let work = builder(git, root, "image-samples", &[])?;
    commit_images(&work, &library)?;
    change_images(&work)?;
    Ok(vec![work.path])
}
