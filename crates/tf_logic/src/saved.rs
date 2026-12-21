//! Values kept between plays, as Unity's PlayerPrefs: the game keeps them
//! while it plays, and the app reads them from a file and writes them back.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// One saved value: an int, a float or a string, as PlayerPrefs keeps.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SavedValue {
    Int(i32),
    Float(f32),
    String(String),
}

/// Every saved value, by key.
pub type SavedValues = BTreeMap<String, SavedValue>;
