//! Writing the scene's C# scripts into a project and building it.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use tf_logic::Behaviours;

use crate::dotnet::{Dotnet, NoDotnet, command};
use crate::host::{ClassInfo, describe};

/// What every behaviour can use: `Behaviour`, `Thing`, `Position`, `[Tweak]`.
pub const TERRAFORGE_CS: &str =
    include_str!("../../../scripting/TerraForge.Scripting/TerraForge.cs");
/// The program that runs the behaviours in Play mode.
const HOST_CS: &str = include_str!("../../../scripting/TerraForge.Scripting/Host.cs");
/// Phones as motion controllers: `Phone(1).Tilt...`, `WhenPhoneSwung`.
pub const PHONES_CS: &str = include_str!("../../../scripting/TerraForge.Scripting/Phones.cs");

const PROJECT: &str = r#"<Project Sdk="Microsoft.NET.Sdk">
  <PropertyGroup>
    <OutputType>Exe</OutputType>
    <TargetFramework>net10.0</TargetFramework>
    <Nullable>disable</Nullable>
    <ImplicitUsings>disable</ImplicitUsings>
    <LangVersion>latest</LangVersion>
    <DebugType>portable</DebugType>
    <StartupObject>TerraForge.Host</StartupObject>
    <AssemblyName>TerraForgeScripts</AssemblyName>
    <RootNamespace>TerraForge</RootNamespace>
    <InvariantGlobalization>true</InvariantGlobalization>
    <SatelliteResourceLanguages>en</SatelliteResourceLanguages>
    <GenerateDocumentationFile>false</GenerateDocumentationFile>
  </PropertyGroup>
</Project>
"#;

/// The name of the built program.
pub(crate) const DLL: &str = "TerraForgeScripts.dll";

/// Names the scripting library already uses.
const TAKEN: [&str; 9] = [
    "Behaviour",
    "Thing",
    "Position",
    "Variables",
    "Host",
    "HostContext",
    "StepWait",
    "TweakAttribute",
    "ActionAttribute",
];

/// One C# file of the project, and which behaviour it came from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScriptFile {
    /// What has the behaviour: the scene, a Library key or a model key.
    pub key: String,
    /// Its place in that list.
    pub behaviour: usize,
    /// The behaviour's name.
    pub name: String,
    pub class: String,
    /// `Class.cs`.
    pub file: String,
    pub source: String,
}

/// A mistake the C# compiler found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BuildError {
    /// The file, such as `Door.cs`, when the mistake is in one.
    pub file: Option<String>,
    pub line: Option<u32>,
    pub column: Option<u32>,
    /// Such as `CS1002`.
    pub code: String,
    /// The compiler's own words.
    pub message: String,
}

impl BuildError {
    /// A plainer word for the commonest mistakes, if there is one.
    pub fn hint(&self) -> Option<&'static str> {
        Some(match self.code.as_str() {
            "CS1002" => "A ; is missing at the end of a line.",
            "CS1513" => "A } is missing: every { needs a } to close it.",
            "CS1026" => "A ) is missing: every ( needs a ) to close it.",
            "CS1003" | "CS1525" => "Something is missing or extra just before this spot.",
            "CS0103" => "C# doesn't know this name. Check the spelling: capital letters matter.",
            "CS0246" => "C# doesn't know this type. Check the spelling: capital letters matter.",
            "CS1061" => {
                "This doesn't have that member. Check the spelling, or see docs/CSHARP.md for what a behaviour can use."
            }
            "CS0029" | "CS0266" | "CS1503" => {
                "The kinds don't match. A decimal number for a float needs an f at the end, like 1.5f."
            }
            "CS0161" => "The method doesn't give back a value on every path.",
            "CS0101" => "Two classes have the same name. Rename one of them.",
            "CS0115" => {
                "Nothing of that name can be overridden. The event methods are written without override, like void EveryStep(float seconds)."
            }
            _ => return None,
        })
    }

    /// One line for the user, such as `Door.cs line 4: ; expected.`
    pub fn line(&self) -> String {
        let at = match (&self.file, self.line) {
            (Some(f), Some(l)) => format!("{f} line {l}: "),
            (Some(f), None) => format!("{f}: "),
            _ => String::new(),
        };
        let mut s = format!("{at}{}", self.message.trim_end_matches('.'));
        s.push('.');
        if let Some(h) = self.hint() {
            s.push(' ');
            s.push_str(h);
        }
        s
    }
}

/// Why the scripts couldn't be made ready.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PrepareError {
    NoDotnet(NoDotnet),
    /// Two scripts clash, or a class name can't be used.
    Scripts(String),
    /// The compiler found mistakes.
    Build(Vec<BuildError>),
    /// Something else went wrong, such as the work folder not being writable.
    Failed(String),
}

impl PrepareError {
    /// What to tell the user, in plain words.
    pub fn message(&self) -> String {
        match self {
            PrepareError::NoDotnet(n) => n.message(),
            PrepareError::Scripts(s) | PrepareError::Failed(s) => s.clone(),
            PrepareError::Build(errors) => match errors.as_slice() {
                [] => "The C# scripts didn't build.".into(),
                [one] => format!("A C# script has a mistake. {}", one.line()),
                [first, rest @ ..] => format!(
                    "The C# scripts have {} mistakes. The first: {}",
                    rest.len() + 1,
                    first.line()
                ),
            },
        }
    }
}

/// Built scripts, ready to run.
#[derive(Clone, Debug, PartialEq)]
pub struct Prepared {
    pub dotnet: Dotnet,
    /// The project folder.
    pub dir: PathBuf,
    /// The built program.
    pub dll: PathBuf,
    pub files: Vec<ScriptFile>,
    /// Each class with its `[Tweak]` values.
    pub classes: Vec<ClassInfo>,
}

fn is_name(s: &str) -> bool {
    let mut c = s.chars();
    c.next().is_some_and(|c| c.is_alphabetic() || c == '_')
        && c.all(|c| c.is_alphanumeric() || c == '_')
}

/// The scene's C# behaviours as project files: one file a class.
pub fn scripts_in(behaviours: &Behaviours) -> Result<Vec<ScriptFile>, String> {
    let mut by_class: BTreeMap<String, ScriptFile> = BTreeMap::new();
    for (key, list) in behaviours {
        for (b, behaviour) in list.iter().enumerate() {
            let Some(source) = &behaviour.script else {
                continue;
            };
            let class = behaviour.class();
            if !is_name(&class) {
                return Err(format!(
                    "The C# script {:?} needs a class line such as: public class Door : Behaviour",
                    behaviour.name
                ));
            }
            if TAKEN.contains(&class.as_str()) {
                return Err(format!(
                    "The C# script {:?} makes a class called {class}, a name TerraForge already uses. Rename the class.",
                    behaviour.name
                ));
            }
            if let Some(other) = by_class.get(&class) {
                if other.source != *source {
                    return Err(format!(
                        "Two C# scripts, {:?} and {:?}, both make a class called {class}. Rename one of the classes.",
                        other.name, behaviour.name
                    ));
                }
                continue;
            }
            by_class.insert(
                class.clone(),
                ScriptFile {
                    key: key.clone(),
                    behaviour: b,
                    name: behaviour.name.clone(),
                    file: format!("{class}.cs"),
                    class,
                    source: source.clone(),
                },
            );
        }
    }
    Ok(by_class.into_values().collect())
}

/// A new script for a behaviour, with a class named from `name`.
pub fn starter_script(class: &str) -> String {
    format!(
        "using TerraForge;

// A C# behaviour. Put it on a thing in the Library, or on the scene.
// The methods run when their event happens; leave out the ones you don't need.
public class {class} : Behaviour
{{
    // A [Tweak] value shows in the Inspector, where you can change it.
    [Tweak] public float speed = 2f;

    void WhenPlayStarts()
    {{
        ShowText(\"{class} is running\");
    }}

    void EveryStep(float seconds)
    {{
        // Runs 60 times a second. For example, to drift upwards:
        // MoveBy(new Position(0, speed * seconds, 0));
    }}
}}
"
    )
}

/// A stable hash of the project's text, so the same scripts reuse a build.
fn fingerprint(dotnet: &Dotnet, files: &[ScriptFile]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let mut eat = |s: &str| {
        for b in s.bytes().chain([0xff]) {
            h ^= u64::from(b);
            h = h.wrapping_mul(0x0100_0000_01b3);
        }
    };
    eat(&dotnet.version);
    eat(PROJECT);
    eat(TERRAFORGE_CS);
    eat(HOST_CS);
    eat(PHONES_CS);
    for f in files {
        eat(&f.file);
        eat(&f.source);
    }
    h
}

/// Write the project into `dir`: the library, the host, and each script.
pub fn write_project(dir: &Path, files: &[ScriptFile]) -> std::io::Result<()> {
    fs::create_dir_all(dir.join("Scripts"))?;
    fs::write(dir.join("TerraForgeScripts.csproj"), PROJECT)?;
    fs::write(dir.join("TerraForge.cs"), TERRAFORGE_CS)?;
    fs::write(dir.join("Host.cs"), HOST_CS)?;
    fs::write(dir.join("Phones.cs"), PHONES_CS)?;
    for f in files {
        fs::write(dir.join("Scripts").join(&f.file), &f.source)?;
    }
    Ok(())
}

/// The compiler's mistakes in `dotnet build` output, each once.
pub fn parse_errors(output: &str) -> Vec<BuildError> {
    let mut out: Vec<BuildError> = Vec::new();
    for raw in output.lines() {
        let line = raw.trim();
        let Some(at) = line.find(": error ") else {
            continue;
        };
        let (place, rest) = (&line[..at], &line[at + ": error ".len()..]);
        let (code, message) = rest.split_once(": ").unwrap_or(("", rest));
        let message = match message.rfind(" [") {
            Some(i) if message.ends_with(".csproj]") => &message[..i],
            _ => message,
        };
        let (mut file, mut line_no, mut column) = (None, None, None);
        if let Some(open) = place.rfind('(')
            && place.ends_with(')')
        {
            let path = &place[..open];
            let nums: Vec<u32> = place[open + 1..place.len() - 1]
                .split(',')
                .filter_map(|n| n.trim().parse().ok())
                .collect();
            // The name after the last / or \, whichever system built it.
            file = path
                .rsplit(['/', '\\'])
                .next()
                .filter(|n| !n.is_empty())
                .map(str::to_owned);
            line_no = nums.first().copied();
            column = nums.get(1).copied();
        }
        let e = BuildError {
            file,
            line: line_no,
            column,
            code: code.trim().to_owned(),
            message: message.trim().to_owned(),
        };
        if !out.contains(&e) {
            out.push(e);
        }
    }
    out
}

/// Build the project in `dir`. Gives the built program, or the mistakes.
pub fn build(dotnet: &Dotnet, dir: &Path) -> Result<PathBuf, PrepareError> {
    let out_dir = dir.join("out");
    let result = command(&dotnet.path)
        .arg("build")
        .arg(dir.join("TerraForgeScripts.csproj"))
        .args([
            "-c",
            "Release",
            "-nologo",
            "-v",
            "q",
            "-clp:NoSummary",
            "-o",
        ])
        .arg(&out_dir)
        .current_dir(dir)
        .output()
        .map_err(|e| {
            PrepareError::Failed(format!("Couldn't start .NET to build the C# scripts: {e}"))
        })?;
    let text = format!(
        "{}\n{}",
        String::from_utf8_lossy(&result.stdout),
        String::from_utf8_lossy(&result.stderr)
    );
    let dll = out_dir.join(DLL);
    if result.status.success() && dll.is_file() {
        return Ok(dll);
    }
    let errors = parse_errors(&text);
    if errors.is_empty() {
        let tail: Vec<&str> = text
            .lines()
            .filter(|l| !l.trim().is_empty())
            .rev()
            .take(4)
            .collect();
        let tail: Vec<&str> = tail.into_iter().rev().collect();
        return Err(PrepareError::Failed(format!(
            ".NET couldn't build the C# scripts. It said: {}",
            tail.join(" ")
        )));
    }
    Err(PrepareError::Build(errors))
}

/// The .NET name of the computer this TerraForge runs on, for a program
/// that runs on it without .NET installed.
pub fn this_computer_rid() -> &'static str {
    if cfg!(target_os = "windows") {
        "win-x64"
    } else if cfg!(target_os = "macos") {
        if cfg!(target_arch = "aarch64") {
            "osx-arm64"
        } else {
            "osx-x64"
        }
    } else if cfg!(target_arch = "aarch64") {
        "linux-arm64"
    } else {
        "linux-x64"
    }
}

/// The scripts program's file name in a built game's `scripts` folder.
pub fn program_name() -> &'static str {
    if cfg!(target_os = "windows") {
        "TerraForgeScripts.exe"
    } else {
        "TerraForgeScripts"
    }
}

/// Build the scene's C# scripts into a program of their own in `out`, with
/// .NET inside it, so a built game runs them on a computer with no .NET.
/// Returns the program. Needs the .NET SDK here, as Play does.
pub fn publish(
    behaviours: &Behaviours,
    work_root: &Path,
    out: &Path,
) -> Result<PathBuf, PrepareError> {
    let files = scripts_in(behaviours).map_err(PrepareError::Scripts)?;
    let dotnet = crate::find_dotnet().map_err(PrepareError::NoDotnet)?;
    let dir = work_root.join(format!("publish-{:016x}", fingerprint(&dotnet, &files)));
    write_project(&dir, &files).map_err(|e| {
        PrepareError::Failed(format!(
            "Couldn't write the C# project in {}: {e}",
            dir.display()
        ))
    })?;
    let result = command(&dotnet.path)
        .arg("publish")
        .arg(dir.join("TerraForgeScripts.csproj"))
        .args(["-c", "Release", "-r", this_computer_rid()])
        .args([
            "--self-contained",
            "true",
            "-nologo",
            "-v",
            "q",
            "-clp:NoSummary",
        ])
        .arg("-o")
        .arg(out)
        .current_dir(&dir)
        .output()
        .map_err(|e| {
            PrepareError::Failed(format!("Couldn't start .NET to build the C# scripts: {e}"))
        })?;
    let program = out.join(program_name());
    if result.status.success() && program.is_file() {
        return Ok(program);
    }
    let text = format!(
        "{}\n{}",
        String::from_utf8_lossy(&result.stdout),
        String::from_utf8_lossy(&result.stderr)
    );
    let errors = parse_errors(&text);
    if errors.is_empty() {
        let tail: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
        let tail = tail[tail.len().saturating_sub(4)..].join(" ");
        return Err(PrepareError::Failed(format!(
            ".NET couldn't build the C# scripts for the game. It said: {tail}"
        )));
    }
    Err(PrepareError::Build(errors))
}

/// Keep the newest few builds in `root`, so the work folder doesn't grow.
fn tidy(root: &Path, keep: usize) {
    let Ok(read) = fs::read_dir(root) else {
        return;
    };
    let mut dirs: Vec<(std::time::SystemTime, PathBuf)> = read
        .filter_map(Result::ok)
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .collect();
    dirs.sort_by_key(|d| std::cmp::Reverse(d.0));
    for (_, d) in dirs.into_iter().skip(keep) {
        let _ = fs::remove_dir_all(d);
    }
}

/// Make the scene's C# scripts ready to run: find .NET, write the project
/// under `work_root`, and build it, reusing an earlier build of the very
/// same scripts. This takes a few seconds the first time, so run it off the
/// main thread.
pub fn prepare(behaviours: &Behaviours, work_root: &Path) -> Result<Prepared, PrepareError> {
    let files = scripts_in(behaviours).map_err(PrepareError::Scripts)?;
    let dotnet = crate::find_dotnet().map_err(PrepareError::NoDotnet)?;
    prepare_with(&dotnet, files, work_root)
}

/// [`prepare`] with the .NET SDK already found.
pub fn prepare_with(
    dotnet: &Dotnet,
    files: Vec<ScriptFile>,
    work_root: &Path,
) -> Result<Prepared, PrepareError> {
    let dir = work_root.join(format!("{:016x}", fingerprint(dotnet, &files)));
    let failed = |e: std::io::Error| {
        PrepareError::Failed(format!(
            "Couldn't write the C# project in {}: {e}",
            dir.display()
        ))
    };
    let dll = dir.join("out").join(DLL);
    let done = dir.join("built");
    let dll = if done.is_file() && dll.is_file() {
        // Touch it so tidying keeps it.
        let _ = fs::write(&done, b"ok");
        dll
    } else {
        write_project(&dir, &files).map_err(failed)?;
        let dll = build(dotnet, &dir)?;
        fs::write(&done, b"ok").map_err(failed)?;
        tidy(work_root, 6);
        dll
    };
    let classes = describe(dotnet, &dll).map_err(PrepareError::Failed)?;
    Ok(Prepared {
        dotnet: dotnet.clone(),
        dir,
        dll,
        files,
        classes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use tf_logic::{Behaviour, SCENE};

    /// scripting/TerraForge.Scripting/TerraForge.Scripting.csproj is the
    /// project people open in Rider or Visual Studio. It must build the two
    /// files the way Play mode does, so every setting here is in it too.
    #[test]
    fn the_editor_project_has_the_same_settings() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../scripting/TerraForge.Scripting/TerraForge.Scripting.csproj"
        );
        let editor = fs::read_to_string(path).expect("the editor project is there");
        let lines = |text: &str| -> Vec<String> {
            text.lines()
                .map(str::trim)
                .filter(|l| l.starts_with('<') && !l.starts_with("<!--"))
                .map(str::to_owned)
                .collect()
        };
        assert_eq!(
            lines(&editor),
            lines(PROJECT),
            "change scripting/TerraForge.Scripting/TerraForge.Scripting.csproj to match PROJECT"
        );
    }

    #[test]
    fn reads_compiler_mistakes() {
        let out = "\
/tmp/w/Scripts/Door.cs(23,13): error CS1002: ; expected [/tmp/w/TerraForgeScripts.csproj]
/tmp/w/Scripts/Door.cs(23,13): error CS1002: ; expected [/tmp/w/TerraForgeScripts.csproj]
/tmp/w/Scripts/Door.cs(9,5): warning CS0168: The variable 'x' is declared but never used
C:\\Users\\me\\w\\Scripts\\Spin.cs(4,20): error CS0103: The name 'speeed' does not exist in the current context [C:\\w\\TerraForgeScripts.csproj]
CSC : error CS5001: Program does not contain a static 'Main' method";
        let e = parse_errors(out);
        assert_eq!(e.len(), 3, "{e:?}");
        assert_eq!(e[0].file.as_deref(), Some("Door.cs"));
        assert_eq!(e[0].line, Some(23));
        assert_eq!(e[0].column, Some(13));
        assert_eq!(e[0].code, "CS1002");
        assert_eq!(
            e[0].line(),
            "Door.cs line 23: ; expected. A ; is missing at the end of a line."
        );
        assert_eq!(e[1].file.as_deref(), Some("Spin.cs"), "Windows paths too");
        assert!(e[1].message.ends_with("context"));
        assert_eq!(e[2].file, None);
        assert_eq!(e[2].code, "CS5001");
    }

    #[test]
    fn one_file_a_class_and_clashes_are_named() {
        let door = Behaviour::script("Door", "public class Door : Behaviour {}");
        let mut b = Behaviours::new();
        b.insert(SCENE.into(), vec![door.clone()]);
        b.insert("builtin:door".into(), vec![door.clone()]);
        let files = scripts_in(&b).unwrap();
        assert_eq!(files.len(), 1, "the same script on two things is one file");
        assert_eq!(files[0].file, "Door.cs");

        b.insert(
            "model:2".into(),
            vec![Behaviour::script(
                "Other door",
                "public class Door : Behaviour { }",
            )],
        );
        let e = scripts_in(&b).unwrap_err();
        assert!(e.contains("both make a class called Door"), "{e}");

        let mut b = Behaviours::new();
        b.insert(
            SCENE.into(),
            vec![Behaviour::script("x", "public class Thing : Behaviour {}")],
        );
        assert!(scripts_in(&b).unwrap_err().contains("already uses"));
    }

    #[test]
    fn the_starter_script_names_its_class() {
        let s = starter_script("Spinner");
        assert_eq!(tf_logic::script_class(&s).as_deref(), Some("Spinner"));
    }
}
