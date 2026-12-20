//! C# scripts for TerraForge.
//!
//! A scene's C# behaviours are written into a small project together with
//! the TerraForge scripting library (`scripting/TerraForge.Scripting`),
//! built with the .NET 10 SDK on the user's computer, and run in a program
//! of their own that TerraForge talks to one line of JSON per fixed step.
//! A broken script can't take TerraForge down, and nothing from .NET ships
//! with TerraForge: people who only use Logic graphs never need it.
//!
//! - [`find_dotnet`] finds the SDK, or says what to install.
//! - [`prepare`] writes and builds the project, reusing the last build when
//!   nothing changed, and lists each class's tweaks.
//! - [`ScriptHost`] runs the built scripts and implements
//!   [`tf_logic::Scripts`], so [`tf_logic::Game::with_scripts`] can play them.

mod dotnet;
mod host;
mod project;

pub use dotnet::{Dotnet, NoDotnet, find_dotnet};
pub use host::{ClassInfo, ScriptHost, TweakInfo, describe};
pub use project::{
    BuildError, PrepareError, Prepared, ScriptFile, TERRAFORGE_CS, build, parse_errors, prepare,
    prepare_with, program_name, publish, scripts_in, starter_script, this_computer_rid,
    write_project,
};
