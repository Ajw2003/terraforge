//! "What do you want to make?": short guides chained into one goal, so a
//! new user makes one real thing from start to end, one guide at a time.

use super::GuideDef;
use super::list::*;

pub struct PathDef {
    pub id: &'static str,
    pub title: &'static str,
    /// What the guides cover, in a few words.
    pub summary: &'static str,
    pub guides: &'static [&'static GuideDef],
}

pub const WORLD: PathDef = PathDef {
    id: "world",
    title: "A world to walk around",
    summary: "Terrain, ground paint, a lake, a forest and sky, then walk through it.",
    guides: &[
        &NEW_TERRAIN,
        &PAINT_GROUND,
        &LAKE_AND_RIVER,
        &PLANT_A_FOREST,
        &SKY_AND_WEATHER,
        &WALK_AROUND,
    ],
};

pub const SMALL_GAME: PathDef = PathDef {
    id: "small_game",
    title: "A small game 1: a coin that counts",
    summary: "Coin hunt: ground, a player, and a coin with a sound that adds to a score.",
    guides: &[
        &NEW_TERRAIN,
        &CHOOSE_PLAYER,
        &MAKE_A_COIN,
        &MAKE_A_SOUND,
        &COIN_NOTICE,
        &COIN_GOES,
        &COIN_COUNT,
    ],
};

pub const SMALL_GAME_2: PathDef = PathDef {
    id: "small_game_2",
    title: "A small game 2: a menu, winning, then share it",
    summary: "Coin hunt goes on: a main menu and a score, winning and losing, more coins, then a game anyone can play.",
    guides: &[
        &GAME_UI,
        &GAME_UI_START,
        &WIN_SCREENS,
        &WIN_AT_FIVE,
        &WIN_SHOWN,
        &WIN_LOSE,
        &PLACE_COINS,
        &PLAYTEST,
        &BUILD_GAME,
    ],
};

pub const MODELS: PathDef = PathDef {
    id: "models",
    title: "Models for a game",
    summary: "A prop, a painted texture, a material, then game-ready and placed in your world.",
    guides: &[&GAME_PROP, &PAINT_A_TEXTURE, &MAKE_A_MATERIAL, &GAME_READY],
};

pub const CHARACTER: PathDef = PathDef {
    id: "character",
    title: "A character that moves",
    summary: "Rig a character, animate a shot, render pictures.",
    guides: &[&RIG_A_CHARACTER, &SHORT_SHOT, &RENDER_PICTURES],
};

pub const PICTURES: PathDef = PathDef {
    id: "pictures",
    title: "Pictures and video",
    summary: "A painted look, an effect, a short shot, then render pictures.",
    guides: &[
        &PAINTED_LOOK,
        &MAKE_AN_EFFECT,
        &SHORT_SHOT,
        &RENDER_PICTURES,
    ],
};

pub const PHONE_GAMES: PathDef = PathDef {
    id: "phone_games",
    title: "Phone mini games: tilt and twist",
    summary: "Two games from an empty scene, made with Logic boxes and a phone: tilt to roll a marble into a goal, and twist like a key to open a safe.",
    guides: &[
        &PHONE_READY,
        &PHONE_MARBLE,
        &PHONE_MARBLE_GOAL,
        &PHONE_MARBLE_WALL,
        &PHONE_SAFE,
        &PHONE_SAFE_TWIST,
        &PHONE_SAFE_DOOR,
        &PHONE_SAFE_OPEN,
        &PHONE_SAFE_SPOT,
    ],
};

pub const PHONE_GAMES_2: PathDef = PathDef {
    id: "phone_games_2",
    title: "Phone mini games: swing and point",
    summary: "Two more games from an empty scene, made with Logic boxes and a phone: swing to ring a bell, and point to pop targets.",
    guides: &[
        &PHONE_READY,
        &PHONE_BELL,
        &PHONE_BELL_STRENGTH,
        &PHONE_BELL_RING,
        &PHONE_AIM,
        &PHONE_AIM_BOARD,
        &PHONE_AIM_ACROSS,
        &PHONE_AIM_UP,
        &PHONE_TARGETS,
        &PHONE_TARGETS_MORE,
    ],
};

/// Every path, in the order "What do you want to make?" lists them.
pub const PATHS: [&PathDef; 8] = [
    &WORLD,
    &SMALL_GAME,
    &SMALL_GAME_2,
    &PHONE_GAMES,
    &PHONE_GAMES_2,
    &MODELS,
    &CHARACTER,
    &PICTURES,
];

pub fn find(id: &str) -> Option<&'static PathDef> {
    PATHS.into_iter().find(|p| p.id == id)
}
