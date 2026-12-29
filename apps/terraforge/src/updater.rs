//! Updates: checks GitHub Releases for a newer TerraForge, downloads the
//! file for this computer and installs it, then the new version opens.
//!
//! - Windows: runs the installer, which closes TerraForge, installs over it
//!   and opens the new version.
//! - Mac (Apple silicon): a helper script waits for TerraForge to close,
//!   swaps `TerraForge.app` for the one in the new disk image and opens it
//!   (packaging/macos/apply-update.sh).
//! - Linux (x64): the new AppImage is downloaded next to the running one; a
//!   helper script puts it in the old one's place and opens it
//!   (packaging/linux/apply-update.sh).
//!
//! Anywhere else, or when the app's folder can't be written to, Settings >
//! Updates offers the releases page instead.
//!
//! The check reads the public "latest release" page of the GitHub API, so it
//! needs no sign-in. It runs on its own thread and never blocks the editor.
//! How a release gets there is in README.md, "Make a new release".

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

use crate::help::Note;
use eframe::egui::{self, RichText};

/// The version of this build, from Cargo.toml.
pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
/// The newest releases. The whole list is read, not only GitHub's "latest"
/// release, so a newer release whose build failed (and so has no installer)
/// cannot hide an older one that has.
const RELEASES_API: &str = "https://api.github.com/repos/Ajw2003/terraforge/releases?per_page=20";
pub const RELEASES_PAGE: &str = "https://github.com/Ajw2003/terraforge/releases";
/// The end of each package's file name on every release. Each build uses
/// its own; the tests use all three.
pub const WINDOWS_SUFFIX: &str = "-windows-x64-setup.exe";
#[allow(dead_code)]
pub const MAC_SUFFIX: &str = "-macos-arm64.dmg";
#[allow(dead_code)]
pub const LINUX_SUFFIX: &str = "-linux-x64.AppImage";

/// The package this build looks for. Builds with no package of their own
/// (Intel Macs, Linux on ARM) look for the Windows installer, only to tell
/// that a release is ready; they offer the releases page instead of
/// installing it.
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
const PACKAGE_SUFFIX: &str = MAC_SUFFIX;
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
const PACKAGE_SUFFIX: &str = LINUX_SUFFIX;
#[cfg(not(any(
    all(target_os = "macos", target_arch = "aarch64"),
    all(target_os = "linux", target_arch = "x86_64")
)))]
const PACKAGE_SUFFIX: &str = WINDOWS_SUFFIX;

/// Packages are tens of megabytes; anything far bigger is not one.
const MAX_INSTALLER_BYTES: u64 = 512 * 1024 * 1024;

/// A newer release that has this computer's package.
#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    /// "0.2.0", without the leading "v".
    pub version: String,
    /// The release's page, with its notes.
    pub page: String,
    /// The package's file name and download address.
    pub file_name: String,
    pub url: String,
    pub size: u64,
    /// (version, notes) of every published release newer than this
    /// TerraForge, newest first, as written on the releases page. Notes can
    /// be empty. Shown in Help > What's new.
    pub notes: Vec<(String, String)>,
}

/// What a check found.
#[derive(Clone, Debug, PartialEq)]
pub enum Found {
    UpToDate,
    Available(Release),
    /// A newer release is published but has no package for this computer:
    /// it is still being built, or its build failed.
    NoInstallerYet(String),
}

/// Where the update stands, shown in Settings > Updates.
#[derive(Clone, Debug, PartialEq, Default)]
pub enum Status {
    #[default]
    NotChecked,
    Checking,
    UpToDate,
    Available(Release),
    NoInstallerYet(String),
    Downloading {
        release: Release,
        done: u64,
    },
    /// The installer or update helper is running and TerraForge is closing.
    Installing,
    Failed(String),
}

enum Msg {
    Checked(Result<Found, String>),
    Progress(u64),
    Downloaded(Result<PathBuf, String>),
}

/// The update state the editor keeps.
#[derive(Default)]
pub struct Updater {
    pub status: Status,
    rx: Option<Receiver<Msg>>,
    /// Set when a check started at launch finds an update, so the editor
    /// can add one notice for it.
    pub found_at_start: Option<String>,
    started_at_launch: bool,
    /// Why this copy can't install an update itself (see
    /// [`install_problem`]), worked out when an update is found.
    pub install_problem: Option<String>,
}

impl Updater {
    /// Starts a check in the background, unless one is running already.
    pub fn check(&mut self, ctx: &egui::Context, at_launch: bool) {
        if matches!(
            self.status,
            Status::Checking | Status::Downloading { .. } | Status::Installing
        ) {
            return;
        }
        self.status = Status::Checking;
        self.started_at_launch = at_launch;
        let (tx, rx) = channel();
        self.rx = Some(rx);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = fetch_releases().and_then(|json| match json {
                Some(json) => pick_from_list(&json, CURRENT_VERSION),
                None => Ok(Found::UpToDate),
            });
            tx.send(Msg::Checked(result)).ok();
            ctx.request_repaint();
        });
    }

    /// Downloads the package of the release found by the last check.
    pub fn download(&mut self, ctx: &egui::Context) {
        let Status::Available(release) = &self.status else {
            return;
        };
        let release = release.clone();
        self.status = Status::Downloading {
            release: release.clone(),
            done: 0,
        };
        let (tx, rx) = channel();
        self.rx = Some(rx);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = download_installer(&release, &tx, &ctx);
            tx.send(Msg::Downloaded(result)).ok();
            ctx.request_repaint();
        });
    }

    /// Takes in what the background thread found. Call once a frame. When
    /// the package has been downloaded its install is started and
    /// TerraForge is asked to close; closing keeps unsaved changes in the
    /// autosave.
    pub fn poll(&mut self, ctx: &egui::Context) {
        let Some(rx) = &self.rx else { return };
        while let Ok(msg) = rx.try_recv() {
            match msg {
                Msg::Checked(Ok(Found::Available(release))) => {
                    if self.started_at_launch {
                        self.found_at_start = Some(release.version.clone());
                    }
                    self.install_problem = install_problem();
                    self.status = Status::Available(release);
                }
                Msg::Checked(Ok(Found::UpToDate)) => self.status = Status::UpToDate,
                Msg::Checked(Ok(Found::NoInstallerYet(version))) => {
                    self.status = Status::NoInstallerYet(version);
                }
                Msg::Checked(Err(e)) => {
                    // A failed check at launch (no internet, say) stays quiet.
                    self.status = if self.started_at_launch {
                        Status::NotChecked
                    } else {
                        Status::Failed(format!("Could not check for updates: {e}"))
                    };
                }
                Msg::Progress(done) => {
                    if let Status::Downloading { done: d, .. } = &mut self.status {
                        *d = done;
                    }
                }
                Msg::Downloaded(Ok(path)) => match start_install(&path) {
                    Ok(()) => {
                        self.status = Status::Installing;
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                    Err(e) => self.status = Status::Failed(e),
                },
                Msg::Downloaded(Err(e)) => {
                    self.status = Status::Failed(format!("Could not download the update: {e}"));
                }
            }
        }
    }

    /// The release waiting to be installed, if any.
    pub fn waiting_release(&self) -> Option<&Release> {
        match &self.status {
            Status::Available(r) | Status::Downloading { release: r, .. } => Some(r),
            _ => None,
        }
    }

    /// The version waiting to be installed, if any.
    pub fn ready_version(&self) -> Option<&str> {
        match &self.status {
            Status::Available(r) | Status::Downloading { release: r, .. } => Some(&r.version),
            _ => None,
        }
    }
}

/// The Updates section of the Settings window. Returns true when What's new
/// was pressed, to open it in the help panel.
pub fn settings_section(
    ui: &mut egui::Ui,
    updater: &mut Updater,
    check_on_start: &mut bool,
) -> bool {
    let mut whats_new = false;
    crate::ui_kit::heading(ui, crate::ui_kit::Kind::Files, "Updates");
    ui.horizontal(|ui| {
        ui.label(format!("This is TerraForge {CURRENT_VERSION}."));
        if ui
            .button(format!("What's new in {CURRENT_VERSION}"))
            .note("What changed in this version and the ones before, at the foot of the left column. Works with no internet.")
            .clicked()
        {
            whats_new = true;
        }
    });
    ui.checkbox(check_on_start, "Check for updates when TerraForge opens")
        .note("Looks for a newer version on the TerraForge releases page. It never installs anything without asking.");
    let ctx = ui.ctx().clone();
    match updater.status.clone() {
        Status::NotChecked => {
            if ui.button("Check for updates").clicked() {
                updater.check(&ctx, false);
            }
        }
        Status::Checking => {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("Checking for updates...");
            });
        }
        Status::UpToDate => {
            ui.label("TerraForge is up to date.");
            if ui.button("Check again").clicked() {
                updater.check(&ctx, false);
            }
        }
        Status::NoInstallerYet(version) => {
            ui.label(format!(
                "TerraForge {version} is on the releases page, but its download for this computer is not there yet. It usually appears about 20 minutes after the release is published. If it does not, that release's build for this computer failed."
            ));
            ui.horizontal(|ui| {
                if ui.button("Check again").clicked() {
                    updater.check(&ctx, false);
                }
                if ui.button("Open the releases page").clicked() {
                    ctx.open_url(egui::OpenUrl::new_tab(RELEASES_PAGE));
                }
            });
        }
        Status::Available(release) => {
            ui.label(
                RichText::new(format!(
                    "TerraForge {} is ready to install.",
                    release.version
                ))
                .color(ui.visuals().hyperlink_color),
            );
            if let Some(problem) = &updater.install_problem {
                ui.label(problem);
            }
            ui.horizontal(|ui| {
                if updater.install_problem.is_none() {
                    if ui
                        .button("Install and restart")
                        .note(format!(
                            "Downloads the new version ({}), closes TerraForge and opens the new version. Changes not saved are kept in the autosave.",
                            megabytes(release.size)
                        ))
                        .clicked()
                    {
                        updater.download(&ctx);
                    }
                } else if ui.button("Open the releases page").clicked() {
                    ctx.open_url(egui::OpenUrl::new_tab(RELEASES_PAGE));
                }
                if ui
                    .button("What's new")
                    .note(format!(
                        "What changed in TerraForge {}, at the foot of the left column.",
                        release.version
                    ))
                    .clicked()
                {
                    whats_new = true;
                }
            });
        }
        Status::Downloading { release, done } => {
            let fraction = if release.size > 0 {
                (done as f32 / release.size as f32).clamp(0.0, 1.0)
            } else {
                0.0
            };
            ui.label(format!("Downloading TerraForge {}...", release.version));
            ui.add(egui::ProgressBar::new(fraction).text(format!(
                "{} of {}",
                megabytes(done),
                megabytes(release.size)
            )));
        }
        Status::Installing => {
            ui.label("Installing. TerraForge opens again when it is done.");
        }
        Status::Failed(e) => {
            ui.label(RichText::new(e).color(ui.visuals().warn_fg_color));
            if ui.button("Try again").clicked() {
                updater.check(&ctx, false);
            }
        }
    }
    whats_new
}

fn megabytes(bytes: u64) -> String {
    format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
}

/// "v0.2.0", "0.2" or "0.2.0-beta" as (major, minor, patch). Anything after a
/// "-" or "+" is ignored.
pub fn parse_version(text: &str) -> Option<(u64, u64, u64)> {
    let text = text.trim().trim_start_matches(['v', 'V']);
    let core = text.split(['-', '+']).next()?;
    let mut parts = core.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next().map_or(Some(0), |p| p.parse().ok())?;
    let patch = parts.next().map_or(Some(0), |p| p.parse().ok())?;
    if parts.next().is_some() {
        return None;
    }
    Some((major, minor, patch))
}

/// Whether `latest` is a newer version than `current`.
pub fn is_newer(latest: &str, current: &str) -> bool {
    match (parse_version(latest), parse_version(current)) {
        (Some(l), Some(c)) => l > c,
        _ => false,
    }
}

/// The best update in the GitHub API's list of releases: the newest
/// published release (not a draft or pre-release) that is newer than
/// `current` and has this computer's package.
pub fn pick_from_list(json: &serde_json::Value, current: &str) -> Result<Found, String> {
    pick_from_list_for(json, current, PACKAGE_SUFFIX)
}

/// [`pick_from_list`] for the package whose file name ends with `suffix`.
pub fn pick_from_list_for(
    json: &serde_json::Value,
    current: &str,
    suffix: &str,
) -> Result<Found, String> {
    let list = json
        .as_array()
        .ok_or("the releases page gave an answer TerraForge does not understand")?;
    let mut best: Option<Release> = None;
    let mut without_installer: Option<String> = None;
    let mut problem = None;
    let mut notes: Vec<(String, String)> = Vec::new();
    for r in list {
        if r["draft"].as_bool() == Some(true) || r["prerelease"].as_bool() == Some(true) {
            continue;
        }
        let Some(tag) = r["tag_name"].as_str() else {
            continue;
        };
        if !is_newer(tag, current) {
            continue;
        }
        notes.push((
            tag.trim_start_matches(['v', 'V']).to_string(),
            r["body"].as_str().unwrap_or_default().to_string(),
        ));
        match pick_release_for(r, current, suffix) {
            Ok(Some(release)) => {
                if best
                    .as_ref()
                    .is_none_or(|b| is_newer(&release.version, &b.version))
                {
                    best = Some(release);
                }
            }
            Ok(None) => {
                let version = tag.trim_start_matches(['v', 'V']).to_string();
                if without_installer
                    .as_ref()
                    .is_none_or(|w| is_newer(&version, w))
                {
                    without_installer = Some(version);
                }
            }
            Err(e) => problem = Some(e),
        }
    }
    match (best, without_installer, problem) {
        (Some(mut release), _, _) => {
            // Only the versions this update brings: not one newer than it.
            notes.retain(|(v, _)| !is_newer(v, &release.version));
            notes.sort_by_key(|n| std::cmp::Reverse(parse_version(&n.0)));
            release.notes = notes;
            Ok(Found::Available(release))
        }
        (None, _, Some(e)) => Err(e),
        (None, Some(version), None) => Ok(Found::NoInstallerYet(version)),
        (None, None, None) => Ok(Found::UpToDate),
    }
}

/// One release from the GitHub API, if it is newer than `current` and
/// already has the package whose file name ends with `suffix`.
pub fn pick_release_for(
    json: &serde_json::Value,
    current: &str,
    suffix: &str,
) -> Result<Option<Release>, String> {
    let tag = json["tag_name"]
        .as_str()
        .ok_or("the releases page gave an answer TerraForge does not understand")?;
    if !is_newer(tag, current) {
        return Ok(None);
    }
    let version = tag.trim_start_matches(['v', 'V']).to_string();
    let installer = json["assets"].as_array().and_then(|assets| {
        assets
            .iter()
            .find(|a| a["name"].as_str().is_some_and(|n| n.ends_with(suffix)))
    });
    // A new release gets its packages about 20 minutes after it is made.
    // Until then it counts as not there yet.
    let Some(installer) = installer else {
        return Ok(None);
    };
    let url = installer["browser_download_url"]
        .as_str()
        .unwrap_or_default();
    if !url.starts_with("https://github.com/") {
        return Err("the download address is not on GitHub".into());
    }
    let file_name = installer["name"].as_str().unwrap_or_default().to_string();
    if file_name.contains(['/', '\\']) || file_name.contains("..") {
        return Err("the download's file name is not usable".into());
    }
    Ok(Some(Release {
        version,
        page: json["html_url"]
            .as_str()
            .filter(|p| p.starts_with("https://github.com/"))
            .unwrap_or(RELEASES_PAGE)
            .to_string(),
        file_name,
        url: url.to_string(),
        size: installer["size"].as_u64().unwrap_or(0),
        notes: vec![(
            tag.trim_start_matches(['v', 'V']).to_string(),
            json["body"].as_str().unwrap_or_default().to_string(),
        )],
    }))
}

// ring is used instead of rustls's default (aws-lc), which needs extra
// build tools on Windows. ring lacks post-quantum key exchange, which does
// not matter for downloading a public package from GitHub.
#[allow(deprecated)]
fn agent() -> ureq::Agent {
    let tls = ureq::tls::TlsConfig::builder()
        .provider(ureq::tls::TlsProvider::Rustls)
        .unversioned_rustls_crypto_provider(Arc::new(rustls::crypto::ring::default_provider()))
        .build();
    ureq::Agent::config_builder()
        .tls_config(tls)
        .user_agent(format!("TerraForge/{CURRENT_VERSION}"))
        .timeout_connect(Some(Duration::from_secs(15)))
        .build()
        .new_agent()
}

/// The newest releases, or `None` when GitHub does not know the repository.
fn fetch_releases() -> Result<Option<serde_json::Value>, String> {
    let mut response = match agent()
        .get(RELEASES_API)
        .header("Accept", "application/vnd.github+json")
        .call()
    {
        Ok(r) => r,
        Err(ureq::Error::StatusCode(404)) => return Ok(None),
        Err(ureq::Error::StatusCode(403 | 429)) => {
            return Err("GitHub is limiting checks right now. Try again in an hour.".into());
        }
        Err(e) => return Err(plain_error(&e)),
    };
    let text = response
        .body_mut()
        .read_to_string()
        .map_err(|e| plain_error(&e))?;
    serde_json::from_str(&text)
        .map(Some)
        .map_err(|e| e.to_string())
}

fn plain_error(e: &ureq::Error) -> String {
    match e {
        ureq::Error::Io(_) | ureq::Error::HostNotFound | ureq::Error::ConnectionFailed => {
            "TerraForge could not reach GitHub. Check the internet connection.".into()
        }
        ureq::Error::Timeout(_) => "GitHub took too long to answer.".into(),
        other => other.to_string(),
    }
}

/// Where the downloaded package goes. On Linux that is next to the
/// running AppImage, so it can be renamed over it in one step.
fn download_path(release: &Release) -> Result<PathBuf, String> {
    if cfg!(target_os = "linux") {
        let app = install_target()?;
        let dir = app.parent().ok_or("the AppImage has no folder")?;
        return Ok(dir.join(".TerraForge-update.AppImage"));
    }
    let dir = std::env::temp_dir().join("TerraForge-update");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir.join(&release.file_name))
}

fn download_installer(
    release: &Release,
    tx: &Sender<Msg>,
    ctx: &egui::Context,
) -> Result<PathBuf, String> {
    let path = download_path(release)?;
    let part = path.with_extension("part");
    let response = agent()
        .get(&release.url)
        .call()
        .map_err(|e| plain_error(&e))?;
    let mut reader = response
        .into_body()
        .into_with_config()
        .limit(MAX_INSTALLER_BYTES)
        .reader();
    let mut file = std::fs::File::create(&part).map_err(|e| e.to_string())?;
    let mut buf = vec![0u8; 64 * 1024];
    let mut done = 0u64;
    loop {
        let n = reader.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        file.write_all(&buf[..n]).map_err(|e| e.to_string())?;
        done += n as u64;
        tx.send(Msg::Progress(done)).ok();
        ctx.request_repaint();
    }
    file.flush().map_err(|e| e.to_string())?;
    drop(file);
    if release.size > 0 && done != release.size {
        std::fs::remove_file(&part).ok();
        return Err("the download stopped partway. Try again.".into());
    }
    std::fs::rename(&part, &path).map_err(|e| e.to_string())?;
    Ok(path)
}

/// What an update replaces: the running AppImage on Linux, the
/// `TerraForge.app` folder on a Mac. Windows' installer finds its own way.
fn install_target() -> Result<PathBuf, String> {
    if cfg!(target_os = "linux") {
        return match std::env::var_os("APPIMAGE") {
            Some(app) if !app.is_empty() => Ok(PathBuf::from(app)),
            _ => Err(
                "TerraForge installs its own updates only when it runs from its AppImage.".into(),
            ),
        };
    }
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    mac_install_target(&exe)
}

/// The `TerraForge.app` an update can replace, for the program `exe`.
pub fn mac_install_target(exe: &Path) -> Result<PathBuf, String> {
    let Some(bundle) = crate::start_folder::mac_app_bundle(exe) else {
        return Err(
            "TerraForge installs its own updates only when it runs as TerraForge.app.".into(),
        );
    };
    // macOS runs an app it has not seen moved from a read-only copy ("App
    // Translocation"), and an app opened inside its disk image is on a
    // read-only volume; neither can be replaced.
    let text = bundle.to_string_lossy();
    if text.contains("/AppTranslocation/") || text.starts_with("/Volumes/") {
        return Err("Move TerraForge into the Applications folder and open it from there, and it can install its own updates.".into());
    }
    Ok(bundle)
}

/// Why this copy of TerraForge can't install an update itself, or `None`
/// when it can. Then Settings > Updates offers the releases page instead.
pub fn install_problem() -> Option<String> {
    if cfg!(windows) {
        return None;
    }
    if PACKAGE_SUFFIX == WINDOWS_SUFFIX {
        return Some("TerraForge installs its own updates on Windows, Macs with Apple silicon and 64-bit Linux. Get the new version from the releases page.".into());
    }
    let target = match install_target() {
        Ok(t) => t,
        Err(e) => return Some(e),
    };
    let dir = target.parent()?;
    if !folder_is_writable(dir) {
        return Some(format!(
            "TerraForge can't write to {}, so it can't replace itself there. Get the new version from the releases page.",
            dir.display()
        ));
    }
    None
}

/// Whether a file can be made in `dir`.
fn folder_is_writable(dir: &Path) -> bool {
    let probe = dir.join(format!(".terraforge-write-check-{}", std::process::id()));
    let ok = std::fs::File::create(&probe).is_ok();
    std::fs::remove_file(&probe).ok();
    ok
}

/// Starts the installer: it shows its progress, asks nothing, closes
/// TerraForge if it is still open, and opens the new version when done.
#[cfg(windows)]
fn start_install(path: &Path) -> Result<(), String> {
    std::process::Command::new(path)
        .args([
            "/SILENT",
            "/SUPPRESSMSGBOXES",
            "/NORESTART",
            "/CLOSEAPPLICATIONS",
            "/RELAUNCH",
        ])
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("Could not start the installer: {e}"))
}

/// The script that finishes the update once TerraForge has closed.
#[cfg(target_os = "macos")]
const APPLY_UPDATE: &str = include_str!("../../../packaging/macos/apply-update.sh");
#[cfg(all(unix, not(target_os = "macos")))]
const APPLY_UPDATE: &str = include_str!("../../../packaging/linux/apply-update.sh");

/// Starts the helper script that waits for TerraForge to close, puts the
/// downloaded package in place and opens the new version.
#[cfg(unix)]
fn start_install(path: &Path) -> Result<(), String> {
    use std::os::unix::process::CommandExt;
    if PACKAGE_SUFFIX == WINDOWS_SUFFIX {
        return Err(format!(
            "TerraForge can't install updates on this computer. The download was saved to {}.",
            path.display()
        ));
    }
    let target = install_target()?;
    std::process::Command::new("/bin/sh")
        .arg("-c")
        .arg(APPLY_UPDATE)
        .arg("terraforge-update")
        .arg(std::process::id().to_string())
        .arg(path)
        .arg(&target)
        // The AppImage sets these for the copy that is closing; the new one
        // sets its own.
        .env_remove("APPIMAGE")
        .env_remove("APPDIR")
        .env_remove("ARGV0")
        .env_remove("OWD")
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        // Its own process group, so closing TerraForge does not stop it.
        .process_group(0)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("Could not start the update: {e}"))
}

#[cfg(not(any(windows, unix)))]
fn start_install(path: &Path) -> Result<(), String> {
    Err(format!(
        "TerraForge can't install updates on this computer. The download was saved to {}.",
        path.display()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn versions_compare_by_number() {
        assert_eq!(parse_version("v0.2.0"), Some((0, 2, 0)));
        assert_eq!(parse_version("0.1"), Some((0, 1, 0)));
        assert_eq!(parse_version("1.2.3-beta"), Some((1, 2, 3)));
        assert_eq!(parse_version("one"), None);
        assert_eq!(parse_version("1.2.3.4"), None);
        assert!(is_newer("v0.10.0", "0.9.0"));
        assert!(is_newer("0.2.0", "0.1.0"));
        assert!(!is_newer("v0.1.0", "0.1.0"));
        assert!(!is_newer("0.1", "0.1.0"));
        assert!(!is_newer("v0.0.9", "0.1.0"));
        assert!(!is_newer("nightly", "0.1.0"));
    }

    fn release_json(tag: &str, assets: serde_json::Value) -> serde_json::Value {
        json!({
            "tag_name": tag,
            "html_url": format!("https://github.com/Ajw2003/terraforge/releases/tag/{tag}"),
            "assets": assets,
        })
    }

    fn installer(name: &str) -> serde_json::Value {
        json!({
            "name": name,
            "size": 9_028_931,
            "browser_download_url": format!("https://github.com/Ajw2003/terraforge/releases/download/v0.2.0/{name}"),
        })
    }

    #[test]
    fn a_newer_release_with_its_installer_is_offered() {
        let json = release_json(
            "v0.2.0",
            json!([
                {"name": "notes.txt", "size": 3, "browser_download_url": "https://github.com/x"},
                installer("TerraForge-0.2.0-windows-x64-setup.exe"),
            ]),
        );
        let r = pick_release_for(&json, "0.1.0", WINDOWS_SUFFIX)
            .unwrap()
            .unwrap();
        assert_eq!(r.version, "0.2.0");
        assert_eq!(r.file_name, "TerraForge-0.2.0-windows-x64-setup.exe");
        assert_eq!(r.size, 9_028_931);
        assert!(r.page.ends_with("/tag/v0.2.0"));
    }

    #[test]
    fn the_same_or_older_release_is_not_offered() {
        let assets = json!([installer("TerraForge-0.1.0-windows-x64-setup.exe")]);
        assert_eq!(
            pick_release_for(
                &release_json("v0.1.0", assets.clone()),
                "0.1.0",
                WINDOWS_SUFFIX
            ),
            Ok(None)
        );
        assert_eq!(
            pick_release_for(&release_json("v0.0.5", assets), "0.1.0", WINDOWS_SUFFIX),
            Ok(None)
        );
    }

    #[test]
    fn a_release_still_building_its_installer_waits() {
        let json = release_json("v0.2.0", json!([]));
        assert_eq!(pick_release_for(&json, "0.1.0", WINDOWS_SUFFIX), Ok(None));
    }

    fn listed(tag: &str, assets: serde_json::Value) -> serde_json::Value {
        let mut r = release_json(tag, assets);
        r["draft"] = json!(false);
        r["prerelease"] = json!(false);
        r
    }

    #[test]
    fn a_newer_release_without_its_installer_does_not_hide_an_older_one() {
        // What happened with v0.4.0: its build failed, so it had no
        // installer, while v0.3.0 had one.
        let list = json!([
            listed("v0.4.0", json!([])),
            listed(
                "v0.3.0",
                json!([installer("TerraForge-0.3.0-windows-x64-setup.exe")])
            ),
            listed(
                "v0.2.0",
                json!([installer("TerraForge-0.2.0-windows-x64-setup.exe")])
            ),
        ]);
        match pick_from_list_for(&list, "0.2.0", WINDOWS_SUFFIX).unwrap() {
            Found::Available(r) => assert_eq!(r.version, "0.3.0"),
            other => panic!("expected 0.3.0, got {other:?}"),
        }
        assert_eq!(
            pick_from_list_for(&list, "0.3.0", WINDOWS_SUFFIX),
            Ok(Found::NoInstallerYet("0.4.0".into()))
        );
        assert_eq!(
            pick_from_list_for(&list, "0.4.0", WINDOWS_SUFFIX),
            Ok(Found::UpToDate)
        );
    }

    #[test]
    fn an_update_brings_the_notes_of_every_version_it_skips() {
        let mut v5 = listed(
            "v0.5.0",
            json!([installer("TerraForge-0.5.0-windows-x64-setup.exe")]),
        );
        v5["body"] = json!("## New\n\n- Five");
        let mut v4 = listed(
            "v0.4.0",
            json!([installer("TerraForge-0.4.0-windows-x64-setup.exe")]),
        );
        v4["body"] = json!("## New\n\n- Four");
        // Still being built, so not the update, and its notes stay out.
        let mut v6 = listed("v0.6.0", json!([]));
        v6["body"] = json!("## New\n\n- Six");
        let old = listed(
            "v0.2.0",
            json!([installer("TerraForge-0.2.0-windows-x64-setup.exe")]),
        );
        let list = json!([v6, v4, old, v5]);
        let Found::Available(r) = pick_from_list_for(&list, "0.2.0", WINDOWS_SUFFIX).unwrap()
        else {
            panic!("expected an update");
        };
        assert_eq!(r.version, "0.5.0");
        assert_eq!(
            r.notes,
            vec![
                ("0.5.0".to_string(), "## New\n\n- Five".to_string()),
                ("0.4.0".to_string(), "## New\n\n- Four".to_string()),
            ]
        );
    }

    #[test]
    fn the_newest_installer_wins_and_drafts_and_pre_releases_are_skipped() {
        let mut draft = listed(
            "v0.9.0",
            json!([installer("TerraForge-0.9.0-windows-x64-setup.exe")]),
        );
        draft["draft"] = json!(true);
        let mut pre = listed(
            "v0.8.0",
            json!([installer("TerraForge-0.8.0-windows-x64-setup.exe")]),
        );
        pre["prerelease"] = json!(true);
        let list = json!([
            draft,
            pre,
            listed(
                "v0.3.0",
                json!([installer("TerraForge-0.3.0-windows-x64-setup.exe")])
            ),
            listed(
                "v0.5.0",
                json!([installer("TerraForge-0.5.0-windows-x64-setup.exe")])
            ),
        ]);
        match pick_from_list_for(&list, "0.2.0", WINDOWS_SUFFIX).unwrap() {
            Found::Available(r) => assert_eq!(r.version, "0.5.0"),
            other => panic!("expected 0.5.0, got {other:?}"),
        }
        assert_eq!(
            pick_from_list_for(&json!([]), "0.2.0", WINDOWS_SUFFIX),
            Ok(Found::UpToDate)
        );
        assert!(
            pick_from_list_for(&json!({"message": "Not Found"}), "0.2.0", WINDOWS_SUFFIX).is_err()
        );
    }

    #[test]
    fn each_computer_picks_its_own_package() {
        let assets = json!([
            installer("TerraForge-0.6.0-windows-x64-setup.exe"),
            installer("TerraForge-0.6.0-macos-arm64.dmg"),
            installer("TerraForge-0.6.0-linux-x64.AppImage"),
        ]);
        let json = release_json("v0.6.0", assets);
        for suffix in [WINDOWS_SUFFIX, MAC_SUFFIX, LINUX_SUFFIX] {
            let r = pick_release_for(&json, "0.5.0", suffix).unwrap().unwrap();
            assert_eq!(r.file_name, format!("TerraForge-0.6.0{suffix}"));
        }
    }

    #[test]
    fn a_failed_mac_build_does_not_hide_the_update_from_linux() {
        // v0.7.0's Mac build failed: Mac copies are offered 0.6.0 and told
        // 0.7.0 is not there yet; Linux copies are offered 0.7.0.
        let list = json!([
            listed(
                "v0.7.0",
                json!([
                    installer("TerraForge-0.7.0-windows-x64-setup.exe"),
                    installer("TerraForge-0.7.0-linux-x64.AppImage"),
                ])
            ),
            listed(
                "v0.6.0",
                json!([
                    installer("TerraForge-0.6.0-macos-arm64.dmg"),
                    installer("TerraForge-0.6.0-linux-x64.AppImage"),
                ])
            ),
        ]);
        match pick_from_list_for(&list, "0.5.0", MAC_SUFFIX).unwrap() {
            Found::Available(r) => assert_eq!(r.version, "0.6.0"),
            other => panic!("expected 0.6.0, got {other:?}"),
        }
        assert_eq!(
            pick_from_list_for(&list, "0.6.0", MAC_SUFFIX),
            Ok(Found::NoInstallerYet("0.7.0".into()))
        );
        match pick_from_list_for(&list, "0.5.0", LINUX_SUFFIX).unwrap() {
            Found::Available(r) => assert_eq!(r.version, "0.7.0"),
            other => panic!("expected 0.7.0, got {other:?}"),
        }
    }

    #[test]
    fn a_mac_app_that_can_replace_itself_is_found() {
        assert_eq!(
            mac_install_target(Path::new(
                "/Applications/TerraForge.app/Contents/MacOS/terraforge"
            )),
            Ok(PathBuf::from("/Applications/TerraForge.app"))
        );
        assert!(mac_install_target(Path::new("/Users/aj/bin/terraforge")).is_err());
        assert!(
            mac_install_target(Path::new(
                "/Volumes/TerraForge/TerraForge.app/Contents/MacOS/terraforge"
            ))
            .is_err()
        );
        assert!(
            mac_install_target(Path::new(
                "/private/var/folders/x/T/AppTranslocation/1234/d/TerraForge.app/Contents/MacOS/terraforge"
            ))
            .is_err()
        );
    }

    #[test]
    fn odd_answers_fail() {
        assert!(pick_release_for(&serde_json::Value::Null, "0.1.0", WINDOWS_SUFFIX).is_err());
        let mut bad = installer("TerraForge-0.2.0-windows-x64-setup.exe");
        bad["browser_download_url"] = json!("https://example.com/setup.exe");
        assert!(
            pick_release_for(
                &release_json("v0.2.0", json!([bad])),
                "0.1.0",
                WINDOWS_SUFFIX
            )
            .is_err()
        );
    }

    /// Asks the real GitHub releases page. Run with `cargo test -p terraforge
    /// live_check -- --ignored`; needs the internet.
    #[test]
    #[ignore]
    fn live_check() {
        let json = fetch_releases()
            .expect("reach GitHub")
            .expect("the repository exists");
        // Pretending to be a very old version, an earlier release with its
        // installer is offered even while the newest one is being built.
        match pick_from_list_for(&json, "0.0.1", WINDOWS_SUFFIX).unwrap() {
            Found::Available(release) => assert!(release.size > 1_000_000),
            other => panic!("expected an update, got {other:?}"),
        }
        // This computer's own package: offered once a release has one, and
        // until then "not there yet", never an error.
        match pick_from_list(&json, "0.0.1").unwrap() {
            Found::Available(release) => assert!(release.size > 1_000_000),
            Found::NoInstallerYet(_) => {}
            Found::UpToDate => panic!("expected an update"),
        }
    }
}
