//! Finding the .NET SDK.

use std::path::{Path, PathBuf};
use std::process::Command;

/// The SDK major version the scripts are built for.
pub const NEEDED: u32 = 10;

/// A .NET SDK that can build the scripts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Dotnet {
    /// The `dotnet` program.
    pub path: PathBuf,
    /// The newest 10.x SDK, such as `10.0.116`.
    pub version: String,
}

/// Why C# scripts can't run on this computer yet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NoDotnet {
    /// No `dotnet` program was found.
    Missing,
    /// `dotnet` is there, but without a 10.x SDK. Holds the SDKs it has.
    NoSdk10(Vec<String>),
}

impl NoDotnet {
    /// What to tell the user, in plain words.
    pub fn message(&self) -> String {
        match self {
            NoDotnet::Missing => {
                "C# scripts need the free .NET 10 SDK from Microsoft, which isn't on this \
                 computer yet. Get it at dot.net/download, then press Play again. \
                 Logic graphs work without it."
                    .into()
            }
            NoDotnet::NoSdk10(found) if found.is_empty() => {
                "C# scripts need the .NET 10 SDK. This computer has .NET, but only the runtime, \
                 which can't build scripts. Get the SDK at dot.net/download, then press Play again."
                    .into()
            }
            NoDotnet::NoSdk10(found) => format!(
                "C# scripts need the .NET 10 SDK. This computer has .NET SDK {}. Get version 10 at \
                 dot.net/download (it sits beside the others), then press Play again.",
                found.join(", ")
            ),
        }
    }
}

fn exe(name: &str) -> String {
    if cfg!(windows) {
        format!("{name}.exe")
    } else {
        name.to_owned()
    }
}

/// Places `dotnet` is installed, most likely first.
fn candidates() -> Vec<PathBuf> {
    let name = exe("dotnet");
    let mut out = Vec::new();
    if let Some(root) = std::env::var_os("DOTNET_ROOT") {
        out.push(PathBuf::from(root).join(&name));
    }
    if let Some(paths) = std::env::var_os("PATH") {
        out.extend(std::env::split_paths(&paths).map(|p| p.join(&name)));
    }
    if let Some(home) = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }) {
        out.push(PathBuf::from(home).join(".dotnet").join(&name));
    }
    if cfg!(windows) {
        for var in ["ProgramFiles", "ProgramW6432"] {
            if let Some(p) = std::env::var_os(var) {
                out.push(PathBuf::from(p).join("dotnet").join(&name));
            }
        }
    } else {
        for p in [
            "/usr/local/share/dotnet",
            "/usr/share/dotnet",
            "/usr/lib/dotnet",
            "/opt/homebrew/opt/dotnet/libexec",
            "/usr/local/opt/dotnet/libexec",
            "/snap/dotnet-sdk/current",
        ] {
            out.push(Path::new(p).join(&name));
        }
    }
    out
}

/// The SDK versions `dotnet --list-sdks` prints, such as `10.0.116`.
pub(crate) fn sdk_versions(listing: &str) -> Vec<String> {
    listing
        .lines()
        .filter_map(|l| l.split_whitespace().next())
        .filter(|v| v.chars().next().is_some_and(|c| c.is_ascii_digit()))
        .map(str::to_owned)
        .collect()
}

fn major(v: &str) -> Option<u32> {
    v.split('.').next()?.parse().ok()
}

pub(crate) fn command(path: &Path) -> Command {
    let mut c = Command::new(path);
    c.env("DOTNET_CLI_TELEMETRY_OPTOUT", "1")
        .env("DOTNET_NOLOGO", "1")
        .env("DOTNET_SKIP_FIRST_TIME_EXPERIENCE", "1")
        .env("DOTNET_CLI_UI_LANGUAGE", "en");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // No console window flashing up.
        c.creation_flags(0x0800_0000);
    }
    c
}

/// Find a .NET 10 SDK on this computer.
pub fn find_dotnet() -> Result<Dotnet, NoDotnet> {
    let mut seen_any = false;
    let mut found = Vec::new();
    for path in candidates() {
        if !path.is_file() {
            continue;
        }
        let Ok(out) = command(&path).arg("--list-sdks").output() else {
            continue;
        };
        seen_any = true;
        let versions = sdk_versions(&String::from_utf8_lossy(&out.stdout));
        if let Some(best) = versions
            .iter()
            .filter(|v| major(v) == Some(NEEDED))
            .max_by_key(|v| {
                v.split(|c: char| !c.is_ascii_digit())
                    .map(|n| n.parse::<u32>().unwrap_or(0))
                    .collect::<Vec<_>>()
            })
        {
            return Ok(Dotnet {
                path,
                version: best.clone(),
            });
        }
        for v in versions {
            if !found.contains(&v) {
                found.push(v);
            }
        }
    }
    if seen_any {
        Err(NoDotnet::NoSdk10(found))
    } else {
        Err(NoDotnet::Missing)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_sdk_list() {
        let list = "8.0.404 [/usr/share/dotnet/sdk]\n10.0.116 [/usr/lib/dotnet/sdk]\n\n";
        assert_eq!(sdk_versions(list), vec!["8.0.404", "10.0.116"]);
        assert_eq!(major("10.0.116"), Some(10));
    }

    #[test]
    fn the_messages_say_what_to_get() {
        assert!(NoDotnet::Missing.message().contains("dot.net/download"));
        assert!(
            NoDotnet::NoSdk10(vec!["8.0.404".into()])
                .message()
                .contains("8.0.404")
        );
    }
}
