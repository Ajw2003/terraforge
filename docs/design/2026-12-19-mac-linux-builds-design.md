# Design: Mac and Linux builds
Date: 2026-12-19. Issue #56. Size: M. Not approved yet: waiting for the owner's yes.
Date: 2026-12-19. Issue #56. Size: M. Approved by the owner on 2026-12-19 ("Build it") and built; choices made while building are in docs/decisions-log.md.
## 1 Intent
Ship TerraForge for macOS (Apple silicon) and Linux (x64) beside the Windows installer, built by the same release workflow, with the in-app updater working on each. Success: pushing a tag like `v0.6.0` puts three files on the release, and an installed copy on any of the three offers and installs the next release by itself.

## 2 Goals, non-goals, anti-goals
Goals:
- CI builds and checks a Mac disk image and a Linux AppImage on every tagged release and on "Run workflow".
- The updater picks the file for the platform it runs on and installs it.
- The packaged app starts in `Documents/TerraForge` on Mac and Linux, as the Windows shortcut does.
- README install steps for Mac and Linux.

Non-goals (this round):
- Intel Macs, Linux on ARM, Flatpak, Snap, .deb or .rpm.
- Code signing and notarising (planned for below; needs the owner's Apple account).
- Signing the Windows installer.

Anti-goals:
- Breaking or slowing the Windows release that works today.
- A release where one platform's failed build hides the update from the others.
- Bundling graphics drivers or system libraries into the AppImage.

## 3 Constraints
- The app keeps its work in the folder it starts in (`std::env::current_dir()`, apps/terraforge/src/app.rs:318 and about 15 other places). Windows sets that through the shortcut's start folder (packaging/windows/terraforge.iss). A Mac app opened from Finder starts in `/`, and an AppImage starts wherever it was opened from, so both need a fix.
- A Linux release build already works with no changes: checked on 2026-12-19, it builds in about 4 minutes and the binary links only glibc, libm and libgcc_s. winit, Wayland, X11 and Vulkan are opened at run time, so the AppImage needs no extra libraries inside it.
- The updater looks for one file name ending, `-windows-x64-setup.exe` (apps/terraforge/src/updater.rs:25), and installs only on Windows (`run_installer`, updater.rs:499-520).
- The Windows job publishes the release itself and avoids Actions artifact storage on tagged builds; that should stay true.
- ffmpeg is looked for next to the app and on PATH (crates/tf_movie/src/lib.rs:63). An app opened from Finder does not get Homebrew's folders on its PATH.

## 4 Approaches
A. One release workflow, four jobs. A first job makes the GitHub release; Windows, Mac and Linux jobs each build, check and upload their own file to it. Gains: one tag, one release, the three builds run side by side, a failed Mac build leaves Windows and Linux updates working. Costs: windows-release.yml becomes release.yml, and the Windows publish step changes from "create or upload" to "upload".
B. Three separate workflows that each create-or-upload. Gains: the Windows file is untouched. Costs: the three race to create the release, and fixing that needs retry logic in each.
C. Build Mac and Linux from the Windows runner (cross-compiling). Costs: Mac needs Apple's SDK and tools that only run on a Mac; not practical.

Recommended: A.

## 5 Design
### Packages
- **Mac:** `TerraForge-<version>-macos-arm64.dmg`, holding `TerraForge.app` and an Applications shortcut to drag it onto. Built on `macos-latest` (Apple silicon; `macos-14` is no longer offered) by `packaging/macos/build-dmg.sh` with `hdiutil`, which comes with macOS. `Info.plist` sets the version, bundle id `com.terraforge.editor` and "needs macOS 12 or newer". Without a paid Apple account the app is only ad-hoc signed (the Rust linker does this on Apple silicon), so the first open needs System Settings > Privacy & Security > Open Anyway; README says how.
- **Linux:** `TerraForge-<version>-linux-x64.AppImage`, one file you mark as runnable and open. Built on `ubuntu-22.04`, so it runs on any distribution with glibc 2.35 or newer (Ubuntu 22.04, Debian 12, Fedora 36 and later), by `packaging/linux/build-appimage.sh` with appimagetool (a pinned release, checked by its SHA-256). It holds the binary, a `.desktop` file and an icon. TerraForge has no icon yet (the Windows build has none either); AppImage needs one, so a plain placeholder goes in `packaging/icons/` until a real one is made. README notes that very old systems may need `libfuse2`, and the `--appimage-extract-and-run` way round it.
- Both scripts can be run on your own Mac or Linux machine, like build-installer.ps1 on Windows.

### Start folder
In `main.rs`, before the window opens: when the app runs from a package (inside a `.app` bundle on Mac, or with the `APPIMAGE` variable set on Linux), make `~/Documents/TerraForge` if needed and start there. `cargo run` and the Windows build behave as today. On Mac, the ffmpeg search also looks in `/opt/homebrew/bin` and `/usr/local/bin`.

### Updater
- The file it looks for depends on the platform: `-windows-x64-setup.exe`, `-macos-arm64.dmg` or `-linux-x64.AppImage`. On any other platform (Intel Mac, ARM Linux) it says a new version is out and offers "Open the releases page", as non-Windows builds do today.
- **Linux:** downloads the new AppImage next to the running one, marks it runnable, renames it over the old file (safe while it runs on Linux), starts it and closes. If the folder can't be written to, it offers the releases page instead.
- **Mac:** downloads the disk image, then starts a small helper script and closes. The helper waits for TerraForge to close, mounts the image read-only and hidden, copies the new `TerraForge.app` beside the old one, swaps them, unmounts and opens the new app. If the app's folder can't be written to (for example /Applications for a user who is not an administrator), it offers the releases page instead. The app downloads the file itself, so macOS does not mark it as quarantined and no Gatekeeper prompt appears on update.
- "Install and restart" shows on all three when the platform's file is there. The text "its installer is not there yet" stays true per platform.
- The parts that choose files and plan the swap are plain functions with unit tests; the steps that touch the disk are checked in CI.

### CI (release.yml)
- `release` job: on a tag, checks the tag matches Cargo.toml (moved from the Windows job) and makes the release if it does not exist.
- `windows` job: today's steps, unchanged except it only uploads.
- `macos` and `linux` jobs: `cargo test --workspace`, build, package, then check: the image mounts and holds an app with the right version (Mac); the AppImage extracts and has the right files (Linux); a pretend update swaps an older copy for this one and the new copy reports the new version; the app starts under a virtual screen with software Vulkan (Linux, allowed to fail like the Windows start check); the live GitHub check test.
- Each job marks the release as a pre-release if its build fails, as Windows does today. "Run workflow" keeps each file as a 3-day download on the run's page.

### Signing and notarising (later, needs you)
The Mac jobs are written so signing switches on by itself once these repository secrets exist, and is skipped until then: `MACOS_CERTIFICATE` (a Developer ID Application certificate as base64 .p12), `MACOS_CERTIFICATE_PASSWORD`, and for notarising an App Store Connect API key: `APPLE_API_KEY` (the .p8 contents), `APPLE_API_KEY_ID`, `APPLE_API_ISSUER`. Getting them needs the Apple Developer Program (US$99 a year). Linux AppImages are not usually signed; nothing is needed there.

### Docs
README: "Install on Mac" and "Install on Linux" next to "Install on Windows", and the release steps name the new workflow. CHANGELOG line, decisions-log entry, Glossary words "disk image" and "AppImage". Settings > Updates wording no longer says Windows only.

The issue's "guided tutorial in the app" item: installing happens before the app runs, so I suggest no new guide; the README steps and the Settings > Updates text cover it. Say if you want one anyway.

## 6 Files touched
New: `.github/workflows/release.yml` (replaces windows-release.yml), `packaging/macos/` (build script, Info.plist, update helper), `packaging/linux/` (build script, .desktop file, AppRun), a placeholder icon in `packaging/icons/`.
Changed: `apps/terraforge/src/updater.rs`, `apps/terraforge/src/main.rs` (start folder), `crates/tf_movie/src/lib.rs` (ffmpeg search on Mac, three lines), `apps/terraforge/src/help/glossary.rs`, README.md, CHANGELOG.md, docs/decisions-log.md.
Not touched: app features, crates/tf_graph, game logic, the graph editor.

## 7 Open questions for the owner
1. Approach A (one release workflow with four jobs)? Recommended.
2. Ship unsigned Mac builds now (users click Open Anyway once), and add signing when you have an Apple Developer account?
3. Skip the in-app guide for this issue?
