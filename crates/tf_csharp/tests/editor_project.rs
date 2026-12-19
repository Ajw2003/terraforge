//! TerraForge.sln, the solution Rider and Visual Studio open for the C# side
//! of scripts (docs/engine/RIDER.md), builds. Needs the .NET 10 SDK; without
//! it this says so and passes, like the other C# tests.

use std::path::Path;
use std::process::Command;

use tf_csharp::find_dotnet;

#[test]
fn the_solution_for_editors_builds() {
    let dotnet = match find_dotnet() {
        Ok(d) => d,
        Err(e) => {
            eprintln!("Skipping: {}", e.message());
            return;
        }
    };
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    // Build somewhere else, so the test leaves no bin/ or obj/ in the repository.
    let artifacts = std::env::temp_dir().join("terraforge-editor-project-test");
    let _ = std::fs::remove_dir_all(&artifacts);
    let out = Command::new(&dotnet.path)
        .arg("build")
        .arg(repo.join("TerraForge.sln"))
        .arg("--artifacts-path")
        .arg(&artifacts)
        .args(["-nologo", "-v", "q"])
        .env("DOTNET_CLI_TELEMETRY_OPTOUT", "1")
        .env("DOTNET_NOLOGO", "1")
        .output()
        .expect("dotnet runs");
    let _ = std::fs::remove_dir_all(&artifacts);
    assert!(
        out.status.success(),
        "TerraForge.sln didn't build:\n{}\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}
