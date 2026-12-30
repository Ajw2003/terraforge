//! Way A: the connector joins the Terra Forge window that is open, so the
//! owner watches the agent work and every change lands in the window's own
//! History.
//!
//! With Settings > AI agents on, the editor listens on 127.0.0.1 (a port
//! the system picks) and writes the port and a new random key to
//! `mcp-link.json` in its work folder. `terraforge --mcp` reads that file,
//! connects, sends the key and, once the editor answers `ok`, passes MCP
//! messages both ways. The editor answers each message at the start of a
//! frame, on the window's own thread, with the same tools as way B. Only
//! this computer can connect, and only a program that can read the work
//! folder knows the key. Stop in the purple bar cuts the agent off.

use super::Tool;
use crate::app::EditorApp;
use crate::help::Note;
use eframe::egui;
use std::io::{BufRead, BufReader, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// The file in the work folder that tells the connector where to join.
pub const LINK_FILE: &str = "mcp-link.json";

/// One message from the agent, and where its answer goes (None: no answer).
type Request = (String, Sender<Option<String>>);

/// The editor's side of the live link.
#[derive(Default)]
pub struct Live {
    on: Option<Listening>,
}

struct Listening {
    requests: Receiver<Request>,
    /// The agent connected now, kept so Stop can cut it off.
    agent: Arc<Mutex<Option<TcpStream>>>,
    stop: Arc<AtomicBool>,
    file: PathBuf,
    tools: Vec<Tool>,
}

impl Drop for Listening {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(s) = self.agent.lock().ok().and_then(|mut a| a.take()) {
            let _ = s.shutdown(std::net::Shutdown::Both);
        }
        let _ = std::fs::remove_file(&self.file);
    }
}

impl Live {
    /// An agent is connected right now.
    pub fn connected(&self) -> bool {
        self.on
            .as_ref()
            .is_some_and(|l| l.agent.lock().is_ok_and(|a| a.is_some()))
    }

    /// Cut the connected agent off. It can join again while the setting is on.
    pub fn stop_agent(&self) {
        if let Some(s) = self
            .on
            .as_ref()
            .and_then(|l| l.agent.lock().ok().and_then(|mut a| a.take()))
        {
            let _ = s.shutdown(std::net::Shutdown::Both);
        }
    }
}

/// A key nobody can guess from outside: two hashes of the time, the
/// process and std's random hash keys.
fn new_key() -> String {
    use std::hash::{BuildHasher, Hasher};
    let part = || {
        let mut h = std::collections::hash_map::RandomState::new().build_hasher();
        h.write_u128(
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos(),
        );
        h.write_u32(std::process::id());
        h.finish()
    };
    format!("{:016x}{:016x}", part(), part())
}

fn listen(ctx: &egui::Context, work_dir: &Path) -> Result<Listening, String> {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).map_err(|e| e.to_string())?;
    listener.set_nonblocking(true).map_err(|e| e.to_string())?;
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    let key = new_key();
    let file = work_dir.join(LINK_FILE);
    let text = serde_json::json!({ "port": port, "key": key, "pid": std::process::id() });
    std::fs::write(&file, text.to_string())
        .map_err(|e| format!("couldn't write {}: {e}", file.display()))?;
    let (send, requests) = channel::<Request>();
    let agent = Arc::new(Mutex::new(None));
    let stop = Arc::new(AtomicBool::new(false));
    let (ctx, agent2, stop2) = (ctx.clone(), agent.clone(), stop.clone());
    std::thread::spawn(move || {
        while !stop2.load(Ordering::Relaxed) {
            match listener.accept() {
                Ok((stream, _)) => serve(stream, &key, &send, &agent2, &ctx),
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    std::thread::sleep(Duration::from_millis(100));
                }
                Err(_) => std::thread::sleep(Duration::from_millis(500)),
            }
        }
    });
    Ok(Listening {
        requests,
        agent,
        stop,
        file,
        tools: super::tools(),
    })
}

/// One agent, until it goes or Stop cuts it off.
fn serve(
    stream: TcpStream,
    key: &str,
    send: &Sender<Request>,
    agent: &Mutex<Option<TcpStream>>,
    ctx: &egui::Context,
) {
    let _ = stream.set_nonblocking(false);
    let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
    let Ok(mut out) = stream.try_clone() else {
        return;
    };
    let mut lines = BufReader::new(stream);
    let mut first = String::new();
    if lines.read_line(&mut first).is_err() || first.trim() != key {
        return;
    }
    let _ = lines.get_ref().set_read_timeout(None);
    if writeln!(out, "ok").is_err() {
        return;
    }
    if let (Ok(mut a), Ok(s)) = (agent.lock(), out.try_clone()) {
        *a = Some(s);
    }
    ctx.request_repaint();
    for line in lines.lines() {
        let Ok(line) = line else { break };
        let (reply, answer) = channel();
        if send.send((line, reply)).is_err() {
            break;
        }
        ctx.request_repaint();
        match answer.recv() {
            Ok(Some(text)) => {
                if writeln!(out, "{text}").and_then(|_| out.flush()).is_err() {
                    break;
                }
            }
            Ok(None) => {}
            Err(_) => break,
        }
    }
    if let Ok(mut a) = agent.lock() {
        *a = None;
    }
    ctx.request_repaint();
}

impl EditorApp {
    /// Each frame: start or stop listening as Settings > AI agents says,
    /// and answer the agent's messages.
    pub fn live_link_frame(&mut self, ctx: &egui::Context) {
        match (self.settings.ai_agents, self.live.on.is_some()) {
            (true, false) => match listen(ctx, &self.project.work_dir) {
                Ok(l) => self.live.on = Some(l),
                Err(e) => {
                    self.settings.ai_agents = false;
                    self.notices
                        .push(format!("AI agents can't join this window: {e}."));
                }
            },
            (false, true) => self.live.on = None,
            _ => {}
        }
        let Some(l) = self.live.on.take() else { return };
        while let Ok((line, reply)) = l.requests.try_recv() {
            let answer = super::answer(self, &l.tools, &line).map(|j| j.to_string());
            let _ = reply.send(answer);
        }
        self.live.on = Some(l);
    }

    /// The purple bar shown while an agent is connected, with Stop.
    pub fn ai_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_centered(|ui| {
            ui.add(egui::Button::new(crate::ui_kit::tag(AI_COLOUR, "AI")).frame(false));
            ui.label(
                egui::RichText::new(
                    "An AI agent is working in this scene. Its changes are in History, marked AI.",
                )
                .strong()
                .color(egui::Color32::WHITE),
            );
            let stop = egui::Button::new(
                egui::RichText::new("Stop")
                    .strong()
                    .color(egui::Color32::BLACK),
            )
            .fill(egui::Color32::from_rgb(220, 80, 80));
            if ui
                .add(stop)
                .note("Cuts the agent off. What it already did stays, and Ctrl+Z undoes it.")
                .clicked()
            {
                self.live.stop_agent();
                self.message = "Stopped the AI agent. Its changes stay; Ctrl+Z undoes them.".into();
            }
        });
    }
}

/// The colour of the AI mark, in History and the bar.
pub const AI_COLOUR: egui::Color32 = egui::Color32::from_rgb(160, 110, 220);

/// The connector's side: join an open editor, if one is listening here.
pub fn join(work_dir: &Path) -> Option<TcpStream> {
    let text = std::fs::read_to_string(work_dir.join(LINK_FILE)).ok()?;
    let link: serde_json::Value = serde_json::from_str(&text).ok()?;
    let port = u16::try_from(link["port"].as_u64()?).ok()?;
    let key = link["key"].as_str()?;
    let addr = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    let mut s = TcpStream::connect_timeout(&addr, Duration::from_secs(1)).ok()?;
    s.set_read_timeout(Some(Duration::from_secs(3))).ok()?;
    writeln!(s, "{key}").ok()?;
    let mut answer = String::new();
    BufReader::new(s.try_clone().ok()?)
        .read_line(&mut answer)
        .ok()?;
    s.set_read_timeout(None).ok()?;
    (answer.trim() == "ok").then_some(s)
}

/// Pass MCP messages between the AI app (stdin and stdout) and the editor.
pub fn pipe(editor: TcpStream) -> i32 {
    let Ok(mut to_editor) = editor.try_clone() else {
        return 1;
    };
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines() {
            let Ok(line) = line else { break };
            if writeln!(to_editor, "{line}").is_err() {
                break;
            }
        }
        let _ = to_editor.shutdown(std::net::Shutdown::Write);
    });
    let mut out = std::io::stdout().lock();
    for line in BufReader::new(editor).lines() {
        let Ok(line) = line else { break };
        if writeln!(out, "{line}").and_then(|_| out.flush()).is_err() {
            break;
        }
    }
    0
}
