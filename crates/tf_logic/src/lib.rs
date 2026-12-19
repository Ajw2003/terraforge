//! Game rules for TerraForge. A behaviour is a Logic graph on a thing, or on
//! the whole scene. This crate holds the one list of words shared by the
//! graph and C# ([`vocab`]), the boxes ([`node`]), checking a graph
//! ([`check`]), running behaviours in Play mode ([`run`]) and writing a
//! graph as the matching C# ([`csharp`]). No UI and no graphics.
//! docs/LOGIC.md has the rest.

pub mod check;
pub mod csharp;
pub mod node;
pub mod run;
pub mod vocab;

pub use check::{Issue, check};
pub use csharp::{Line, class_name};
pub use node::{Behaviour, Behaviours, LogicNode, SCENE, ThingRef, Value};
pub use run::{Game, GameFrame, KeyChange, LogicError, MAX_RUNS_A_STEP};
pub use vocab::{Group, Op, Pin, PinKind, Word};
