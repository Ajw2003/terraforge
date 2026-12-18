//! Updates: checks GitHub Releases for a newer TerraForge, downloads its
//! Windows installer and runs it, then the installer opens the new version.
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
/// The end of the installer's file name on every release.
const INSTALLER_SUFFIX: &str = "-windows-x64-setup.exe";
/// Installers are a few megabytes; anything far bigger is not one.
const MAX_INSTALLER_BYTES: u64 = 512 * 1024 * 1024;

/// A newer release that has a Windows installer.
#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    /// "0.2.0", without the leading "v".
    pub version: String,
    /// The release's page, with its notes.
    pub page: String,
    /// The installer's file name and download address.
    pub file_name: String,
    pub url: String,
    pub size: u64,
}

/// What a check found.
#[derive(Clone, Debug, PartialEq)]
pub enum Found {
    UpToDate,
    Available(Release),
    /// A newer release is published but has no installer: it is still
    /// being built, or its build failed.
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
    /// The installer is running and TerraForge is closing.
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

    /// Downloads the installer of the release found by the last check.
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
    /// the installer has been downloaded it is started and TerraForge is
    /// asked to close; closing keeps unsaved changes in the autosave.
    pub fn poll(&mut self, ctx: &egui::Context) {
        let Some(rx) = &self.rx else { return };
        while let Ok(msg) = rx.try_recv() {
            match msg {
                Msg::Checked(Ok(Found::Available(release))) => {
                    if self.started_at_launch {
                        self.found_at_start = Some(release.version.clone());
                    }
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
                Msg::Downloaded(Ok(path)) => match run_installer(&path) {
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

    /// The version waiting to be installed, if any.
    pub fn ready_version(&self) -> Option<&str> {
        match &self.status {
            Status::Available(r) | Status::Downloading { release: r, .. } => Some(&r.version),
            _ => None,
        }
    }
}

/// The Updates section of the Settings window.
pub fn settings_section(ui: &mut egui::Ui, updater: &mut Updater, check_on_start: &mut bool) {
    ui.label(RichText::new("Updates").strong());
    ui.label(format!("This is TerraForge {CURRENT_VERSION}."));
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
                "TerraForge {version} is on the releases page, but its installer is not there yet. It usually appears about 20 minutes after the release is published. If it does not, that release's build failed."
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
            ui.horizontal(|ui| {
                if cfg!(windows) {
                    if ui
                        .button("Install and restart")
                        .note(format!(
                            "Downloads the installer ({}), closes TerraForge and opens the new version. Changes not saved are kept in the autosave.",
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
                    .note("Opens the release notes in your browser.")
                    .clicked()
                {
                    ctx.open_url(egui::OpenUrl::new_tab(&release.page));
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
/// `current` and has its Windows installer.
pub fn pick_from_list(json: &serde_json::Value, current: &str) -> Result<Found, String> {
    let list = json
        .as_array()
        .ok_or("the releases page gave an answer TerraForge does not understand")?;
    let mut best: Option<Release> = None;
    let mut without_installer: Option<String> = None;
    let mut problem = None;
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
        match pick_release(r, current) {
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
        (Some(release), _, _) => Ok(Found::Available(release)),
        (None, _, Some(e)) => Err(e),
        (None, Some(version), None) => Ok(Found::NoInstallerYet(version)),
        (None, None, None) => Ok(Found::UpToDate),
    }
}

/// One release from the GitHub API, if it is newer than `current` and
/// already has its Windows installer.
pub fn pick_release(json: &serde_json::Value, current: &str) -> Result<Option<Release>, String> {
    let tag = json["tag_name"]
        .as_str()
        .ok_or("the releases page gave an answer TerraForge does not understand")?;
    if !is_newer(tag, current) {
        return Ok(None);
    }
    let version = tag.trim_start_matches(['v', 'V']).to_string();
    let installer = json["assets"].as_array().and_then(|assets| {
        assets.iter().find(|a| {
            a["name"]
                .as_str()
                .is_some_and(|n| n.ends_with(INSTALLER_SUFFIX))
        })
    });
    // A new release gets its installer about 20 minutes after it is made.
    // Until then it counts as not there yet.
    let Some(installer) = installer else {
        return Ok(None);
    };
    let url = installer["browser_download_url"]
        .as_str()
        .unwrap_or_default();
    if !url.starts_with("https://github.com/") {
        return Err("the installer's download address is not on GitHub".into());
    }
    let file_name = installer["name"].as_str().unwrap_or_default().to_string();
    if file_name.contains(['/', '\\']) || file_name.contains("..") {
        return Err("the installer's file name is not usable".into());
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
    }))
}

// ring is used instead of rustls's default (aws-lc), which needs extra
// build tools on Windows. ring lacks post-quantum key exchange, which does
// not matter for downloading a public installer from GitHub.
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

/// The folder downloaded installers go in.
fn download_dir() -> PathBuf {
    std::env::temp_dir().join("TerraForge-update")
}

fn download_installer(
    release: &Release,
    tx: &Sender<Msg>,
    ctx: &egui::Context,
) -> Result<PathBuf, String> {
    let dir = download_dir();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = dir.join(&release.file_name);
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

/// Starts the installer: it shows its progress, asks nothing, closes
/// TerraForge if it is still open, and opens the new version when done.
#[cfg(windows)]
fn run_installer(path: &Path) -> Result<(), String> {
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

#[cfg(not(windows))]
fn run_installer(path: &Path) -> Result<(), String> {
    Err(format!(
        "Installing updates works on Windows only. The installer was saved to {}.",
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
        let r = pick_release(&json, "0.1.0").unwrap().unwrap();
        assert_eq!(r.version, "0.2.0");
        assert_eq!(r.file_name, "TerraForge-0.2.0-windows-x64-setup.exe");
        assert_eq!(r.size, 9_028_931);
        assert!(r.page.ends_with("/tag/v0.2.0"));
    }

    #[test]
    fn the_same_or_older_release_is_not_offered() {
        let assets = json!([installer("TerraForge-0.1.0-windows-x64-setup.exe")]);
        assert_eq!(
            pick_release(&release_json("v0.1.0", assets.clone()), "0.1.0"),
            Ok(None)
        );
        assert_eq!(
            pick_release(&release_json("v0.0.5", assets), "0.1.0"),
            Ok(None)
        );
    }

    #[test]
    fn a_release_still_building_its_installer_waits() {
        let json = release_json("v0.2.0", json!([]));
        assert_eq!(pick_release(&json, "0.1.0"), Ok(None));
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
        match pick_from_list(&list, "0.2.0").unwrap() {
            Found::Available(r) => assert_eq!(r.version, "0.3.0"),
            other => panic!("expected 0.3.0, got {other:?}"),
        }
        assert_eq!(
            pick_from_list(&list, "0.3.0"),
            Ok(Found::NoInstallerYet("0.4.0".into()))
        );
        assert_eq!(pick_from_list(&list, "0.4.0"), Ok(Found::UpToDate));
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
        match pick_from_list(&list, "0.2.0").unwrap() {
            Found::Available(r) => assert_eq!(r.version, "0.5.0"),
            other => panic!("expected 0.5.0, got {other:?}"),
        }
        assert_eq!(pick_from_list(&json!([]), "0.2.0"), Ok(Found::UpToDate));
        assert!(pick_from_list(&json!({"message": "Not Found"}), "0.2.0").is_err());
    }

    #[test]
    fn odd_answers_fail() {
        assert!(pick_release(&serde_json::Value::Null, "0.1.0").is_err());
        let mut bad = installer("TerraForge-0.2.0-windows-x64-setup.exe");
        bad["browser_download_url"] = json!("https://example.com/setup.exe");
        assert!(pick_release(&release_json("v0.2.0", json!([bad])), "0.1.0").is_err());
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
        match pick_from_list(&json, "0.0.1").unwrap() {
            Found::Available(release) => assert!(release.size > 1_000_000),
            other => panic!("expected an update, got {other:?}"),
        }
    }
}
