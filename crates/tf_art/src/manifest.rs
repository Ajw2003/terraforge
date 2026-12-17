//! `terraforge-images.json`: one list per export folder that says what each
//! saved PNG is and how Unity should bring it in. The TerraForge package in
//! Unity reads it when the pictures are copied into Assets and sets each
//! picture's import settings, and cuts sprite sheets into frames.
//!
//! Rectangles and pivots use Unity's way of counting: from the bottom left.

use serde::{Deserialize, Serialize};
use std::path::Path;

pub const FILE_NAME: &str = "terraforge-images.json";
pub const FORMAT: &str = "terraforge-images";
pub const VERSION: u32 = 1;

/// What a picture is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// One item icon or card picture: a single sprite.
    Icon,
    /// Several frames on one picture: one sprite per frame.
    SpriteSheet,
    /// A big picture, such as a store image or a loading screen.
    Still,
}

/// One frame of a sprite sheet, in pixels.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Frame {
    pub name: String,
    /// Left edge.
    pub x: u32,
    /// Bottom edge, counted up from the bottom of the sheet (Unity's way).
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

/// One saved picture.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    /// The PNG's file name, in the same folder as the list.
    pub file: String,
    pub kind: Kind,
    /// What the picture shows, in words ("Pine tree, three-quarter").
    pub shows: String,
    pub width: u32,
    pub height: u32,
    /// Unity "Pixels Per Unit": with it, one metre in TerraForge is one
    /// unit in Unity, so sprites come in at their real size.
    pub pixels_per_unit: f32,
    /// Where the sprite's anchor is, 0..1 from the bottom left. For a
    /// character, the point between its feet. For a sprite sheet it is
    /// counted inside each frame.
    pub pivot: [f32; 2],
    /// "bilinear" (smooth) or "point" (sharp pixels).
    pub filter: String,
    /// "none" (exact colours) or "high_quality" (smaller, nearly exact).
    pub compression: String,
    /// Unity "Max Size": the smallest power of two that fits the picture.
    pub max_size: u32,
    pub mipmaps: bool,
    /// Sprite sheets only: each frame, in play order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub frames: Vec<Frame>,
    /// Sprite sheets only: frames per second to play them at.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fps: Option<f32>,
    /// Sprite sheets only: whether the animation loops.
    #[serde(default, skip_serializing_if = "Option::is_none", rename = "loop")]
    pub looping: Option<bool>,
}

impl Entry {
    /// Settings that suit each kind; frames, pivot and size are filled in
    /// by the caller.
    pub fn new(
        file: impl Into<String>,
        kind: Kind,
        shows: impl Into<String>,
        size: (u32, u32),
    ) -> Self {
        Self {
            file: file.into(),
            kind,
            shows: shows.into(),
            width: size.0,
            height: size.1,
            pixels_per_unit: 100.0,
            pivot: [0.5, 0.5],
            filter: "bilinear".into(),
            compression: match kind {
                Kind::Still => "high_quality",
                Kind::Icon | Kind::SpriteSheet => "none",
            }
            .into(),
            max_size: max_size(size),
            mipmaps: false,
            frames: Vec::new(),
            fps: None,
            looping: None,
        }
    }
}

/// Unity's Max Size for a picture: the smallest power of two from 32 to
/// 16384 that holds its longer side.
pub fn max_size((w, h): (u32, u32)) -> u32 {
    w.max(h).next_power_of_two().clamp(32, 16384)
}

/// Turn a cell counted from the top (as the sheet is drawn) into Unity's
/// rectangle counted from the bottom.
pub fn frame_from_top(
    name: impl Into<String>,
    sheet_height: u32,
    cell: crate::sheet::Cell,
) -> Frame {
    Frame {
        name: name.into(),
        x: cell.x,
        y: sheet_height - cell.y - cell.height,
        w: cell.width,
        h: cell.height,
    }
}

/// The whole list.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Manifest {
    pub format: String,
    pub version: u32,
    pub images: Vec<Entry>,
}

impl Default for Manifest {
    fn default() -> Self {
        Self {
            format: FORMAT.into(),
            version: VERSION,
            images: Vec::new(),
        }
    }
}

impl Manifest {
    /// The list in `folder`, or an empty one if there is none or it cannot
    /// be read. (A list from a newer TerraForge is started again.)
    pub fn load(folder: &Path) -> Self {
        std::fs::read_to_string(folder.join(FILE_NAME))
            .ok()
            .and_then(|t| serde_json::from_str::<Manifest>(&t).ok())
            .filter(|m| m.format == FORMAT && m.version == VERSION)
            .unwrap_or_default()
    }

    /// Add a picture, replacing any entry for the same file.
    pub fn put(&mut self, entry: Entry) {
        match self.images.iter_mut().find(|e| e.file == entry.file) {
            Some(e) => *e = entry,
            None => self.images.push(entry),
        }
    }

    pub fn save(&self, folder: &Path) -> Result<(), String> {
        let path = folder.join(FILE_NAME);
        let text = serde_json::to_string_pretty(self).expect("plain data");
        std::fs::create_dir_all(folder)
            .and_then(|_| std::fs::write(&path, text))
            .map_err(|e| format!("Could not save {}: {e}", path.display()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sheet::Grid;

    #[test]
    fn max_size_is_a_power_of_two_that_fits() {
        assert_eq!(max_size((128, 128)), 128);
        assert_eq!(max_size((300, 20)), 512);
        assert_eq!(max_size((1, 1)), 32);
        assert_eq!(max_size((3840, 2160)), 4096);
        assert_eq!(max_size((40000, 10)), 16384);
    }

    #[test]
    fn frames_are_counted_from_the_bottom() {
        let g = Grid::new(4, Some(2), (10, 10), 1);
        let (_, h) = g.size();
        assert_eq!(h, 23);
        // The first frame is at the top of the sheet: its bottom edge is
        // 12 pixels up from the sheet's bottom.
        let top_left = frame_from_top("a", h, g.cell(0));
        assert_eq!((top_left.x, top_left.y), (1, 12));
        let bottom_right = frame_from_top("d", h, g.cell(3));
        assert_eq!((bottom_right.x, bottom_right.y), (12, 1));
    }

    #[test]
    fn saves_loads_and_replaces_by_file_name() {
        let dir = std::env::temp_dir().join(format!("tf_art_manifest_{}", std::process::id()));
        let mut m = Manifest::load(&dir);
        assert!(m.images.is_empty());
        m.put(Entry::new("a.png", Kind::Icon, "A", (64, 64)));
        let mut sheet = Entry::new("walk.png", Kind::SpriteSheet, "Walk", (100, 50));
        sheet.frames.push(Frame {
            name: "walk_0".into(),
            x: 0,
            y: 0,
            w: 50,
            h: 50,
        });
        sheet.fps = Some(12.0);
        sheet.looping = Some(true);
        m.put(sheet);
        m.put(Entry::new("a.png", Kind::Icon, "A again", (128, 128)));
        m.save(&dir).unwrap();

        let text = std::fs::read_to_string(dir.join(FILE_NAME)).unwrap();
        assert!(text.contains("\"kind\": \"sprite_sheet\""));
        assert!(text.contains("\"loop\": true"));
        let back = Manifest::load(&dir);
        assert_eq!(back, m);
        assert_eq!(back.images.len(), 2);
        assert_eq!(back.images[0].shows, "A again");
        assert_eq!(back.images[0].max_size, 128);
        let _ = std::fs::remove_dir_all(dir);
    }
}
