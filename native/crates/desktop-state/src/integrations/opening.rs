use std::path::{Path, PathBuf};

use super::{
    CustomIntegration, FoundEditor, FoundShell,
    error::{EditorError, LaunchTarget, ShellError},
    launch::{detached_plan, shell_plan, spawn},
    probe::{Probe, SystemProbe},
};

fn launch_editor_at(
    program: &Path,
    arguments: Vec<String>,
    target: LaunchTarget,
) -> Result<(), EditorError> {
    if !SystemProbe.exists(program) {
        return Err(EditorError::ExecutableMissing {
            target,
            path: program.to_path_buf(),
        });
    }
    spawn(&detached_plan(program, arguments, None))
        .map_err(|error| EditorError::of_spawn(target, &error))
}

pub(crate) fn launch_editor(found: &FoundEditor, target: &Path) -> Result<(), EditorError> {
    launch_editor_at(
        &found.path,
        vec![target.to_string_lossy().into_owned()],
        LaunchTarget::Editor(found.editor.clone()),
    )
}

pub(crate) fn launch_custom_editor(
    custom: &CustomIntegration,
    target: &Path,
) -> Result<(), EditorError> {
    launch_editor_at(
        &custom.path,
        custom.arguments_for(target),
        LaunchTarget::CustomEditor(custom.path.clone()),
    )
}

pub(crate) fn launch_shell(found: &FoundShell, path: &Path) -> Result<(), ShellError> {
    if !SystemProbe.exists(&found.path) {
        return Err(ShellError::ExecutableMissing {
            shell: found.shell,
            path: found.path.clone(),
        });
    }
    log::info!(
        "launching {} at path: {}",
        found.shell.label(),
        found.path.display()
    );
    let interpreter = SystemProbe.variable("comspec");
    spawn(&shell_plan(found, path, interpreter.as_deref()))
        .map_err(|error| ShellError::LaunchFailed(error.to_string()))
}

pub(crate) fn launch_custom_shell(
    custom: &CustomIntegration,
    path: &Path,
) -> Result<(), ShellError> {
    if !SystemProbe.exists(&custom.path) {
        return Err(ShellError::CustomExecutableMissing(custom.path.clone()));
    }
    log::info!("launching custom shell at path: {}", custom.path.display());
    spawn(&detached_plan(
        &custom.path,
        custom.arguments_for(path),
        Some(path),
    ))
    .map_err(|error| ShellError::LaunchFailed(error.to_string()))
}

pub(crate) fn git_on_path() -> Option<PathBuf> {
    super::shells::find_git_on_path(&SystemProbe)
}
