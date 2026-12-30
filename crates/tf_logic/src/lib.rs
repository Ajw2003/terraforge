//! Game rules for TerraForge. A behaviour is a Logic graph on a thing, or on
//! the whole scene. This crate holds the one list of words shared by the
//! graph and C# ([`vocab`]), the boxes ([`node`]), checking a graph
//! ([`check`]), types and scope as C# has them ([`types`]), running behaviours in Play mode ([`run`]) and writing a
//! graph as the matching C# ([`csharp`]). No UI and no graphics.
//! docs/LOGIC.md has the rest.

// A mistake is rare and stops play, so its size in a Result costs nothing
// worth a Box at every call.
#![allow(clippy::result_large_err)]

pub mod check;
pub mod csharp;
pub mod defs;
pub(crate) mod fast;
pub mod fill;
pub mod input;
pub mod items;
pub mod json;
pub mod links;
pub mod names;
pub mod node;
pub mod others;
pub mod plan;
pub mod player_code;
pub mod rotation;
pub mod run;
pub mod saved;
pub mod scripts;
pub mod search;
pub mod types;
pub mod vocab;

pub use check::{Issue, check};
pub use csharp::{Line, class_name};
pub use defs::{EnumDef, MethodDef, Param, StructDef};
pub use items::Items;
pub use node::PinInfo;
pub use node::{
    Behaviour, Behaviours, Field, LogicNode, PLAYER, SCENE, ThingRef, Value, script_class,
};
pub use others::{link_scene, scene_issues};
pub use run::{
    ANIMATIONS, AnimDo, Animation, EffectDo, Game, GameFrame, KeyChange, LogicError, Looks,
    MAX_RUNS_A_STEP, ScreenChange, SoundDo, SoundPlay, find_sound, sound_key,
};
pub use saved::{SavedValue, SavedValues};
pub use scripts::{
    ScriptAnswer, ScriptAsk, ScriptBody, ScriptCommand, ScriptError, ScriptEvent, ScriptFrame,
    ScriptInstance, ScriptMade, ScriptMessage, ScriptStart, ScriptStep, ScriptThing, Scripts,
};
pub use tf_physics::{ALL_LAYERS, DEFAULT_RAYCAST, ForceMode, Layers, Touch};
pub use types::{Typing, VarRef};
pub use vocab::{Elem, Group, Op, Pin, PinKind, Word};
