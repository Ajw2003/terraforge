//! The link to Drop Motion's runtime on this computer: start it if asked,
//! read its `/game` feed into the phone seats on a thread of its own, and
//! send buzzes back. The runtime does the hotspot, the HTTPS page and the QR
//! join (Windows only for now); Terra Forge only reads what it hands over.

use std::io::{ErrorKind, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::process::Child;
#[cfg(windows)]
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use tungstenite::{Message, WebSocket};

use crate::feed;
use crate::phones::SharedPhones;

/// The port Drop Motion's launcher gives its PC-only listener.
pub const PORT: u16 = 8780;
/// The PC-only feed of every phone's input.
pub const GAME_URL: &str = "ws://127.0.0.1:8780/game";
/// How long the runtime may take to start (the hotspot can be slow).
pub const START_SECONDS: u64 = 120;

/// Where the link is, in words for the Phones panel.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LinkState {
    /// Waiting for Drop Motion to answer.
    Starting,
    Connected,
    /// Something is wrong; the words say what and what to try.
    Problem(String),
    Stopped,
}

impl LinkState {
    pub fn words(&self) -> String {
        match self {
            Self::Starting => "Starting Drop Motion. The hotspot can take a minute.".into(),
            Self::Connected => "Drop Motion is running. Phones can join.".into(),
            Self::Problem(p) => p.clone(),
            Self::Stopped => "Phones are off.".into(),
        }
    }
}

/// What a phone needs to join: the Wi-Fi to join (empty on home Wi-Fi) and
/// the controller page's address. From the runtime's `/api/join`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct JoinDetails {
    pub wifi_name: String,
    pub wifi_password: String,
    pub page: String,
}

impl JoinDetails {
    /// The text a phone camera reads as "join this Wi-Fi", escaped as in
    /// Drop Motion's `controller/js/join.js`.
    pub fn wifi_qr_text(&self) -> String {
        fn esc(s: &str) -> String {
            s.chars()
                .flat_map(|c| match c {
                    '\\' | ';' | ',' | ':' | '"' => vec!['\\', c],
                    _ => vec![c],
                })
                .collect()
        }
        format!(
            "WIFI:T:WPA;S:{};P:{};;",
            esc(&self.wifi_name),
            esc(&self.wifi_password)
        )
    }
}

/// The running link. Dropping it closes the feed and stops a runtime it started.
pub struct DropMotionLink {
    state: Arc<Mutex<LinkState>>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
    launcher: Option<(Child, PathBuf)>,
}

fn addr() -> SocketAddr {
    SocketAddr::from(([127, 0, 0, 1], PORT))
}

/// Is something answering on Drop Motion's port?
pub fn answering() -> bool {
    TcpStream::connect_timeout(&addr(), Duration::from_millis(300)).is_ok()
}

/// The launcher script in a Drop Motion folder.
pub fn launcher_script(folder: &Path) -> PathBuf {
    folder.join("tools").join("launch.ps1")
}

impl DropMotionLink {
    /// Start reading phones into `phones`. When nothing answers yet and
    /// `folder` is a Drop Motion folder, its launcher is started first, as
    /// Drop Motion's Unity package does.
    pub fn start(phones: SharedPhones, folder: Option<&Path>) -> Self {
        let state = Arc::new(Mutex::new(LinkState::Starting));
        let stop = Arc::new(AtomicBool::new(false));
        let mut launcher = None;
        if !answering() {
            match folder {
                Some(f) => match launch(f) {
                    Ok(child) => launcher = Some((child, launcher_script(f))),
                    Err(problem) => {
                        *state.lock().unwrap_or_else(|e| e.into_inner()) =
                            LinkState::Problem(problem);
                        return Self {
                            state,
                            stop,
                            thread: None,
                            launcher: None,
                        };
                    }
                },
                None => {
                    *state.lock().unwrap_or_else(|e| e.into_inner()) = LinkState::Problem(
                        "Drop Motion isn't running. Choose its folder, or start it from its own Start menu item, then press Start phones again.".into(),
                    );
                    return Self {
                        state,
                        stop,
                        thread: None,
                        launcher: None,
                    };
                }
            }
        }
        let (s, st) = (state.clone(), stop.clone());
        let thread = std::thread::Builder::new()
            .name("drop-motion-feed".into())
            .spawn(move || run(phones, s, st))
            .ok();
        Self {
            state,
            stop,
            thread,
            launcher,
        }
    }

    pub fn state(&self) -> LinkState {
        self.state
            .lock()
            .map(|s| s.clone())
            .unwrap_or(LinkState::Stopped)
    }

    /// Close the feed, and stop the runtime if this link started it.
    pub fn stop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
        if let Some((mut child, script)) = self.launcher.take() {
            stop_launcher(&mut child, &script);
        }
        if let Ok(mut s) = self.state.lock() {
            *s = LinkState::Stopped;
        }
    }
}

impl Drop for DropMotionLink {
    fn drop(&mut self) {
        self.stop();
    }
}

fn set(state: &Mutex<LinkState>, to: LinkState) {
    if let Ok(mut s) = state.lock() {
        *s = to;
    }
}

fn run(phones: SharedPhones, state: Arc<Mutex<LinkState>>, stop: Arc<AtomicBool>) {
    let started = Instant::now();
    let mut ever = false;
    while !stop.load(Ordering::Relaxed) {
        match connect() {
            Ok(mut ws) => {
                ever = true;
                set(&state, LinkState::Connected);
                read_feed(&mut ws, &phones, &stop);
                if let Ok(mut p) = phones.lock() {
                    p.leave_all();
                }
                if stop.load(Ordering::Relaxed) {
                    let _ = ws.close(None);
                    break;
                }
                set(
                    &state,
                    LinkState::Problem(
                        "Drop Motion stopped, so the phones left. Trying again every second."
                            .into(),
                    ),
                );
            }
            Err(_) if !ever && started.elapsed().as_secs() > START_SECONDS => set(
                &state,
                LinkState::Problem(format!(
                    "Drop Motion didn't answer in {} seconds. Check its window for a message, or start it from its own Start menu item.",
                    START_SECONDS
                )),
            ),
            Err(_) => {}
        }
        std::thread::sleep(Duration::from_secs(1));
    }
}

fn connect() -> Result<WebSocket<TcpStream>, String> {
    let stream =
        TcpStream::connect_timeout(&addr(), Duration::from_secs(1)).map_err(|e| e.to_string())?;
    let (ws, _) = tungstenite::client(GAME_URL, stream).map_err(|e| e.to_string())?;
    ws.get_ref()
        .set_read_timeout(Some(Duration::from_millis(15)))
        .map_err(|e| e.to_string())?;
    Ok(ws)
}

fn read_feed(ws: &mut WebSocket<TcpStream>, phones: &SharedPhones, stop: &AtomicBool) {
    loop {
        if stop.load(Ordering::Relaxed) {
            return;
        }
        match ws.read() {
            Ok(Message::Text(t)) => {
                if let Some(m) = feed::parse(t.as_str())
                    && let Ok(mut p) = phones.lock()
                {
                    p.apply(&m);
                }
            }
            Ok(Message::Close(_)) => return,
            Ok(_) => {}
            Err(tungstenite::Error::Io(e))
                if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {}
            Err(_) => return,
        }
        let out = phones
            .lock()
            .map(|mut p| p.take_outbox())
            .unwrap_or_default();
        for m in out {
            if ws.send(Message::text(m)).is_err() {
                return;
            }
        }
    }
}

#[cfg(windows)]
fn launch(folder: &Path) -> Result<Child, String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let script = launcher_script(folder);
    if !script.is_file() {
        return Err(format!(
            "Drop Motion's launcher isn't in {}. Choose the folder Drop Motion is installed in.",
            folder.display()
        ));
    }
    Command::new("powershell.exe")
        .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"])
        .arg(&script)
        .args(["-NoBrowser", "-ParentPid", &std::process::id().to_string()])
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|e| format!("Windows PowerShell couldn't start Drop Motion: {e}"))
}

#[cfg(not(windows))]
fn launch(_folder: &Path) -> Result<Child, String> {
    Err("Drop Motion's runtime runs on Windows only for now. Pretend phones work here.".into())
}

#[cfg(windows)]
fn stop_launcher(child: &mut Child, script: &Path) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    // Ask the launcher to stop cleanly first, so it turns the hotspot off.
    if let Ok(mut s) = Command::new("powershell.exe")
        .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"])
        .arg(script)
        .arg("-Stop")
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
    {
        let until = Instant::now() + Duration::from_secs(15);
        while Instant::now() < until && matches!(s.try_wait(), Ok(None)) {
            std::thread::sleep(Duration::from_millis(100));
        }
    }
    let until = Instant::now() + Duration::from_secs(5);
    while Instant::now() < until && matches!(child.try_wait(), Ok(None)) {
        std::thread::sleep(Duration::from_millis(100));
    }
    if matches!(child.try_wait(), Ok(None)) {
        let _ = Command::new("taskkill.exe")
            .args(["/T", "/F", "/PID", &child.id().to_string()])
            .creation_flags(CREATE_NO_WINDOW)
            .status();
    }
}

#[cfg(not(windows))]
fn stop_launcher(child: &mut Child, _script: &Path) {
    let _ = child.kill();
}

/// Ask the runtime what a phone needs to join. `None` while it isn't up.
pub fn join_details() -> Option<JoinDetails> {
    let mut s = TcpStream::connect_timeout(&addr(), Duration::from_millis(300)).ok()?;
    s.set_read_timeout(Some(Duration::from_secs(1))).ok()?;
    s.write_all(b"GET /api/join HTTP/1.0\r\nHost: 127.0.0.1\r\n\r\n")
        .ok()?;
    let mut text = String::new();
    s.read_to_string(&mut text).ok()?;
    let body = text.split_once("\r\n\r\n")?.1;
    let v: serde_json::Value = serde_json::from_str(body).ok()?;
    let get = |k: &str| v.get(k).and_then(|x| x.as_str()).unwrap_or("").to_owned();
    Some(JoinDetails {
        wifi_name: get("ssid"),
        wifi_password: get("passphrase"),
        page: get("padUrl"),
    })
}
