use std::{
    fmt::Write as _,
    fs,
    io::{self, Read, Write},
    path::Path,
};

use anyhow::{Context, Result, bail};
use flate2::read::GzDecoder;
use sha2::{Digest, Sha256};

use crate::workspace::native_root;

const NAME: &str = "dugite-native-v2.56.1-238326e-windows-x64.tar.gz";
const URL: &str = "https://github.com/desktop/dugite-native/releases/download/v2.56.1/dugite-native-v2.56.1-238326e-windows-x64.tar.gz";
const SHA256: &str = "e9fa2c78952aa2c2154c26dbd4999f93269896e9fc902fa9fe840412d4ffdb04";
const MAXIMUM_ARCHIVE_SIZE: u64 = 512 * 1024 * 1024;
const VERSION_MARKER: &str = ".distribution";
const DIRECTORY: &str = "vendor/git";
const STAGING_DIRECTORY: &str = "vendor/git.partial";

pub(crate) fn run() -> Result<()> {
    let root = native_root()?;
    let destination = root.join(DIRECTORY);
    let mut output = io::stdout().lock();
    if is_current(&destination) {
        writeln!(output, "{NAME} is already in {}", destination.display())?;
        return Ok(());
    }

    writeln!(output, "downloading {NAME}")?;
    let archive = download()?;
    verify(&archive)?;

    let staging = root.join(STAGING_DIRECTORY);
    remove_directory(&staging)?;
    fs::create_dir_all(&staging).with_context(|| format!("cannot create {}", staging.display()))?;
    tar::Archive::new(GzDecoder::new(archive.as_slice()))
        .unpack(&staging)
        .context("cannot extract the Git distribution")?;
    fs::write(staging.join(VERSION_MARKER), NAME)?;

    remove_directory(&destination)?;
    fs::rename(&staging, &destination)
        .with_context(|| format!("cannot move the distribution to {}", destination.display()))?;
    writeln!(output, "Git extracted to {}", destination.display())?;
    Ok(())
}

fn is_current(destination: &Path) -> bool {
    fs::read_to_string(destination.join(VERSION_MARKER)).is_ok_and(|marker| marker == NAME)
}

fn download() -> Result<Vec<u8>> {
    let mut response = ureq::get(URL)
        .call()
        .with_context(|| format!("cannot download {URL}"))?;
    let mut archive = Vec::new();
    response
        .body_mut()
        .with_config()
        .limit(MAXIMUM_ARCHIVE_SIZE)
        .reader()
        .read_to_end(&mut archive)
        .context("the download was interrupted")?;
    Ok(archive)
}

fn verify(archive: &[u8]) -> Result<()> {
    let digest = Sha256::digest(archive);
    let actual = digest.iter().fold(String::new(), |mut text, byte| {
        let _infallible = write!(text, "{byte:02x}");
        text
    });
    if actual != SHA256 {
        bail!("checksum mismatch for {NAME}: expected {SHA256}, got {actual}");
    }
    Ok(())
}

fn remove_directory(directory: &Path) -> Result<()> {
    match fs::remove_dir_all(directory) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error).with_context(|| format!("cannot remove {}", directory.display())),
    }
}
