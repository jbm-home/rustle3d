# 55 — In the app stores and package managers

Provenance: the maintainer's brief (ROADMAP M64, 2026-12-09); the public
rules of each catalogue, read on 2026-12-09: AppImageHub
(github.com/AppImage/appimage.github.io, README), the AppImage
specification (update information), Flathub's documentation for app
authors (requirements, submission, verification, metainfo guidelines),
winget (microsoft/winget-pkgs README, Microsoft Learn manifest pages,
winget-create's docs), Homebrew (Acceptable Casks, Package Acceptance
Policy, Security and Supply Chain); the AppStream and Desktop Entry open
specifications. The GPL FAQ (WindowsRuntimeAndGPL, read 2026-12-28) and
Microsoft's PE format specification, for the Visual C++ runtime.

## Status (2026-12-29, M64 step 1)

Done in this repo: the Linux app id, the desktop entry, the AppStream
metainfo and the icon; an AppImage built with each release, with
update information, listed on AppImageHub; winget manifests made and
sent at each release by the release workflow. winget-pkgs has accepted
the package: `winget install Rustle3D.Rustle3D` gives 26.12.28
(checked 2026-12-29). What is left is the command on the site (see "What
is left"). Flathub and Homebrew are paused (2026-12-10, below).

## User story

A user installs Rustle3D the way their system usually installs apps,
`winget install Rustle3D.Rustle3D`, an AppImage from AppImageHub, later
Flathub or `brew install --cask`, and gets each new version the same
way, without the maintainer doing anything by hand at each release.

## Behavior

### Linux: one app id

- The app id is `com.rustle3d.Rustle3D` (the domain rustle3d.com, as
  Flathub asks), was `dev.rustle3d.rustle3d`. It names the GTK
  application (`APPLICATION_ID`, so the window matches the desktop entry
  on Wayland), the desktop entry, the metainfo, the icon and the support
  folder `~/.local/share/com.rustle3d.Rustle3D`.
- At its first launch the app moves the folder of the old id to the new
  name, so the library, presets and settings stay (`projects.dart`).
  `r3d` looks in the old folder first, then the new one, so it finds the
  library before and after the move.
- `packaging/linux/` holds `com.rustle3d.Rustle3D.desktop` (passes
  `desktop-file-validate`), `com.rustle3d.Rustle3D.metainfo.xml`
  (passes `appstreamcli validate`), the icon (the brand mark, SVG) and
  the AppImage's `AppRun`. The metainfo has no `<releases>`: the release
  script adds the version it builds, with its date, to the packaged copy.
  It has no screenshots yet (needed for Flathub, optional elsewhere).

### AppImage

- `scripts/release.sh` on Linux makes
  `Rustle3D-<version>-linux-x86_64.AppImage` beside the `.tar.gz`: the
  same folder in `usr/lib/rustle3d`, the desktop entry, icon and
  metainfo, made by appimagetool 1.9.1 (pinned, its SHA-256 checked).
- It carries update information,
  `gh-releases-zsync|jbm-home|rustle3d|latest|Rustle3D-*-linux-x86_64.AppImage.zsync`,
  and its `.zsync` is published beside it: AppImageUpdate, Gear Lever
  and the like update it from the latest release.
- `Rustle3D.AppImage r3d <args>` runs the command-line tool. The Agents
  guide gives that command inside an AppImage, since the app's own
  folder is mounted only while it runs; the Claude Desktop extension is
  not offered there (no such assistant on Linux).
- The release workflow builds Linux on Ubuntu 22.04, the oldest LTS
  still supported, so the AppImage runs there: AppImageHub tests on the
  oldest supported LTS. Move to the next LTS when 22.04 leaves support
  (April 2027) or its runner goes.
- The release also offers it under a name without the version, as the
  other installers.

### winget

- `packaging/winget/manifests.sh <version> <url> <sha256> <out>` writes
  the three manifests (schema 1.12.0, `winget validate` passes) of
  `Rustle3D.Rustle3D`: Inno Setup installer, a user scope
  (`/CURRENTUSER`, the default) and a machine scope (`/ALLUSERS`), the
  product code of the installer's AppId, and a dependency on
  `Microsoft.VCRedist.2015+.x64`, asked for by winget's review
  (2026-12, pull request 507344): the builds up to 26.12.23 need it.
- The release workflow's `winget` job, after the GitHub release, hashes
  the published installer, writes the manifests and sends them with
  wingetcreate 1.28.1.0 (pinned) as a pull request to
  microsoft/winget-pkgs. It needs the `WINGET_TOKEN` secret, a classic
  token with `public_repo` (fine-grained tokens are refused); without it
  the job does nothing. The first pull request adds the package, the
  next ones each version.
- The installer is not signed. winget does not ask for a signature, but
  its checks run antivirus scans and Defender in a sandbox; a false
  positive is reported to Microsoft.

### Windows: the Visual C++ runtime

- Up to 26.12.23 the app did not start on a Windows without the Visual
  C++ runtime (`VCRUNTIME140_1.dll was not found`). It is now linked
  statically: `.cargo/config.toml` (`crt-static`) for `r3d.exe` and
  `r3d_ffi.dll`, `app/windows/CMakeLists.txt` for the app and its
  plugins. Flutter's own DLL does not need it.
- Its DLLs are not shipped beside the app: the GPL FAQ says they stop
  being "System Libraries" once distributed with the program.
- `packaging/windows/check-imports.py`, run by `release.sh`, reads the
  import tables of the packaged binaries and stops the release if one
  needs these DLLs.

## What is left (the maintainer)

- AppImageHub (done, merged 2026-12-11): one pull request to AppImage/appimage.github.io adding
  `data/Rustle3D` with the line `https://github.com/jbm-home/rustle3d`,
  after the first release with an AppImage. Their bot launches it
  without network and takes a screenshot.
- winget (done, accepted 2026-12, 26.12.28 included): the `WINGET_TOKEN` secret in the repository (Settings >
  Secrets and variables > Actions), from the account that will hold the
  fork of winget-pkgs. A moderator approves the first pull request.
- The site (rustle3dweb, done 2026-12-10) offers the AppImage of each
  release that has one; its winget command shows once `site.winget` in
  `site/src/lib/site.ts` is set to `Rustle3D.Rustle3D`: to do, now that
  winget-pkgs has accepted the package.

## Paused (the maintainer, 2026-12-10)

Flathub and Homebrew are on pause, for the reasons below.

- **Flathub.** Its rules (2026-12-09) say that manifests must not
  contain AI-generated or AI-assisted content and that AI tools must not
  open or automate submission pull requests; AI-generated code must be
  disclosed. So the Flathub manifest (Rust crates vendored with
  flatpak-builder-tools, the Flutter SDK as a source, no network) is not
  written here: the maintainer writes it, or Flathub is dropped. The
  metainfo and desktop entry here are upstream files, which Flathub
  expects in the project. The domain is verified after acceptance, by
  `https://rustle3d.com/.well-known/org.flathub.VerifiedApps.txt` or a
  DNS record (site change, the maintainer's OK).
- **Homebrew.** homebrew/cask takes only apps that pass Gatekeeper:
  our ad hoc signed `.dmg` does not, so a cask needs the Developer ID
  signing and notarization first (Apple Developer Program). It also asks
  for 75 stars, 30 forks or 30 watchers (225, 90, 90 when the author
  submits it). Without both, a tap of our own (`jbm-home/homebrew-tap`,
  `brew install --cask jbm-home/tap/rustle3d`) is possible, but macOS
  would still ask for Open Anyway at the first launch.

## Tests

- The AppImage part of `release.sh` run on a stand-in app folder (WSL
  Debian 13): the AppImage builds, starts the app and `r3d`, its
  metainfo and desktop entry validate, the `.zsync` is written.
- `check-imports.py` fails on the published 26.12.23 (six binaries) and
  must pass on the next Windows build; then start the app in Windows
  Sandbox, which has no Visual C++ runtime.
- `winget validate` on manifests from `manifests.sh`.
- The Linux folder move and the full AppImage are checked at the first
  release that has them (CI); the `winget` job at the first release
  after the secret is set.
