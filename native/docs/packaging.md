# Packaging

`cargo xtask package` turns the workspace into what a user downloads. It
replaces `script/build.ts` and `script/package.ts` for Windows, without
Squirrel, without auto-update and without any tool that Windows does not
already ship.

## What it produces

Everything goes to `native/target/dist/`:

| Path                                | Content                                         |
| ----------------------------------- | ----------------------------------------------- |
| `GitHub Desktop Native/`            | the app folder, ready to run in place           |
| `GitHubDesktopNative-x64.zip`       | that folder, zipped for a portable download     |
| `installer-payload.tar.gz`          | that folder, as embedded in the installer       |
| `GitHub Desktop Native Setup.exe`   | the per-user installer                          |

The app folder holds `GitHub Desktop Native.exe` (the `desktop-app` binary),
the helpers `desktop-process-proxy.exe`, `printenvz.exe` and
`desktop-trampoline.exe`, `uninstall.exe` (the `desktop-uninstaller` binary
of `desktop-install`), the bundled Git as `git/` and `LICENSE.txt` from the
repository root. The app finds Git, the hook proxy and `printenvz.exe` next
to its executable (see `git.md`).

## Steps

1. `cargo build --release` of `desktop-app`, `desktop-process-proxy`,
   `desktop-trampoline` and `desktop-install`. Pass `--debug` to build with
   the dev profile instead, which is enough to check the layout.
2. The app folder is recreated and filled. Git comes from `--git <directory>`,
   then `LOCAL_GIT_DIRECTORY`, then `native/vendor/git`
   (`cargo xtask fetch-git`).
3. The zip is written by the `tar.exe` of Windows
   (`%SystemRoot%\System32\tar.exe -a`).
4. The installer payload is a gzip tarball of the app folder, written by
   `desktop_install::write_payload`.
5. `desktop-installer` is built with `DESKTOP_INSTALLER_PAYLOAD` pointing at
   the payload. Its build script passes the path to `include_bytes!`; without
   the variable it embeds an empty payload, so `cargo build --workspace` still
   works, and such an installer refuses to run.

## Windows resources

`desktop-resources` is a build-script helper. It writes a resource script
with Desktop's icon (`native/assets/windows/icon-logo.ico`, copied from
`app/static/logos/prod/`) as icon 1 and a `VERSIONINFO` block (product
"GitHub Desktop Native", company "GitHub, Inc.", version from the workspace)
and compiles it with `embed-resource`. GPUI loads icon 1 of the executable
for its windows, so the window and taskbar icon come from the same resource.
GPUI already links a manifest with `asInvoker`; the uninstaller does not use
GPUI and gets its own manifest from `desktop-resources`. Without it, Windows
would ask for elevation because of the word "uninstall" in its name.

## Installing

`GitHub Desktop Native Setup.exe` installs for the current user only and
never needs administrator rights, like Squirrel:

- the app folder is extracted to `%LOCALAPPDATA%\GitHubDesktopNative\`; a
  previous installation is first renamed aside and deleted, so a running copy
  of the app makes the installer stop with a message instead of leaving a
  half-replaced folder;
- `GitHub Desktop Native.lnk` is created in the Start menu, under
  `Programs\GitHub, Inc`, and on the desktop;
- an entry is written under
  `HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\GitHubDesktopNative`
  with `DisplayName`, `DisplayIcon`, `DisplayVersion`, `Publisher`,
  `InstallLocation`, `UninstallString`, `QuietUninstallString`,
  `EstimatedSize`, `NoModify` and `NoRepair`;
- the app is started.

While it works it shows Desktop's `win32-installer-splash.gif` in a 400 × 400
window, as Squirrel does. `cargo run -p desktop-installer --example splash`
shows that window without installing anything. Errors are reported in a
message box. The flags `--silent` (no window, no message),
`--no-desktop-shortcut` and `--no-launch` change this behaviour.

## Uninstalling

The uninstall entry runs `uninstall.exe --uninstall`. After a confirmation it
copies itself to `%TEMP%` and restarts from there with
`--finish-uninstall <folder>`, because a program cannot delete the folder it
runs from. The copy removes the app folder, both shortcuts, the
`GitHub, Inc` Start menu folder when it is empty, and the uninstall entry,
then asks `cmd.exe` to delete the copy once it has exited. User data in
`%APPDATA%\GitHub Desktop Native` is kept.

## Tests

`desktop-install` keeps the registry and the shortcuts behind the `Shell`
trait. Its tests install and uninstall into a temporary directory with a
recording `Shell`, and check the uninstall entry values. The real
`WindowsShell` is only exercised by running the installer, which writes to
the Start menu and the registry of the current user.
