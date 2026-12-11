mod files;

use std::{
    env,
    ffi::OsString,
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    process::Command,
};

use anyhow::{Context, Result, bail};

use crate::{
    arguments::path_option,
    workspace::{native_root, repository_root},
};

use self::files::{copy_file, copy_tree, create_zip, recreate_directory};

const DIST_DIRECTORY: &str = "dist";
const APP_DIRECTORY: &str = "GitHub Desktop Native";
const APP_EXECUTABLE: &str = "GitHub Desktop Native.exe";
const SETUP_EXECUTABLE: &str = "GitHub Desktop Native Setup.exe";
const ZIP_FILE: &str = "GitHubDesktopNative-x64.zip";
const PAYLOAD_FILE: &str = "installer-payload.tar.gz";
const PAYLOAD_VARIABLE: &str = "DESKTOP_INSTALLER_PAYLOAD";
const GIT_VARIABLE: &str = "LOCAL_GIT_DIRECTORY";
const HELPERS: [(&str, &str); 4] = [
    ("desktop-process-proxy.exe", "desktop-process-proxy.exe"),
    ("printenvz.exe", "printenvz.exe"),
    ("desktop-trampoline.exe", "desktop-trampoline.exe"),
    ("desktop-uninstaller.exe", "uninstall.exe"),
];
const APP_PACKAGES: [&str; 4] = [
    "desktop-app",
    "desktop-process-proxy",
    "desktop-trampoline",
    "desktop-install",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Profile {
    Release,
    Debug,
}

impl Profile {
    fn of(options: &[String]) -> Self {
        if options.iter().any(|option| option == "--debug") {
            Self::Debug
        } else {
            Self::Release
        }
    }

    const fn directory(self) -> &'static str {
        match self {
            Self::Release => "release",
            Self::Debug => "debug",
        }
    }

    const fn flag(self) -> Option<&'static str> {
        match self {
            Self::Release => Some("--release"),
            Self::Debug => None,
        }
    }
}

struct Build<'a> {
    root: &'a Path,
    profile: Profile,
    packages: &'a [&'a str],
    payload: Option<&'a Path>,
}

fn cargo(build: &Build<'_>) -> Result<()> {
    let cargo = env::var_os("CARGO").unwrap_or_else(|| OsString::from("cargo"));
    let mut command = Command::new(cargo);
    command
        .current_dir(build.root)
        .arg("build")
        .args(build.profile.flag());
    for package in build.packages {
        command.args(["--package", package]);
    }
    match build.payload {
        Some(payload) => command.env(PAYLOAD_VARIABLE, payload),
        None => command.env_remove(PAYLOAD_VARIABLE),
    };
    let status = command.status().context("cannot run cargo")?;
    if !status.success() {
        bail!("cargo build failed for {:?}", build.packages);
    }
    Ok(())
}

fn git_distribution(root: &Path, options: &[String]) -> Result<PathBuf> {
    let directory = path_option(options, "--git")
        .or_else(|| env::var_os(GIT_VARIABLE).map(PathBuf::from))
        .unwrap_or_else(|| root.join("vendor").join("git"));
    if !directory.join("cmd").join("git.exe").is_file() {
        bail!(
            "no Git distribution in {}; run `cargo xtask fetch-git` or pass --git <directory>",
            directory.display()
        );
    }
    Ok(directory)
}

fn target_directory(root: &Path) -> PathBuf {
    env::var_os("CARGO_TARGET_DIR").map_or_else(|| root.join("target"), PathBuf::from)
}

fn assemble(built: &Path, app: &Path, git: &Path) -> Result<()> {
    recreate_directory(app)?;
    copy_file(&built.join("desktop-app.exe"), &app.join(APP_EXECUTABLE))?;
    for (source, destination) in HELPERS {
        copy_file(&built.join(source), &app.join(destination))?;
    }
    copy_tree(git, &app.join("git"))?;
    copy_file(
        &repository_root()?.join("LICENSE"),
        &app.join("LICENSE.txt"),
    )
}

fn write_payload(app: &Path, payload: &Path) -> Result<()> {
    let file = fs::File::create(payload)
        .with_context(|| format!("cannot create {}", payload.display()))?;
    desktop_install::write_payload(app, io::BufWriter::new(file))
        .with_context(|| format!("cannot write {}", payload.display()))
}

pub(crate) fn run(options: &[String]) -> Result<()> {
    let root = native_root()?;
    let profile = Profile::of(options);
    let git = git_distribution(&root, options)?;
    let target = target_directory(&root);
    let built = target.join(profile.directory());
    let dist = target.join(DIST_DIRECTORY);
    let app = dist.join(APP_DIRECTORY);
    let mut output = io::stdout().lock();
    cargo(&Build {
        root: &root,
        profile,
        packages: &APP_PACKAGES,
        payload: None,
    })?;
    assemble(&built, &app, &git)?;
    writeln!(output, "assembled {}", app.display())?;
    let zip = dist.join(ZIP_FILE);
    create_zip(&dist, APP_DIRECTORY, &zip)?;
    writeln!(output, "zipped {}", zip.display())?;
    let payload = dist.join(PAYLOAD_FILE);
    write_payload(&app, &payload)?;
    cargo(&Build {
        root: &root,
        profile,
        packages: &["desktop-installer"],
        payload: Some(&payload),
    })?;
    let setup = dist.join(SETUP_EXECUTABLE);
    copy_file(&built.join("desktop-installer.exe"), &setup)?;
    writeln!(output, "wrote the installer {}", setup.display())?;
    Ok(())
}
