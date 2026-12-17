//! Sprite sheets: frames of an animation laid out in a grid on one picture.

use crate::image::Image;

/// How frames sit on the sheet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Grid {
    pub columns: u32,
    pub rows: u32,
    /// Size of one frame, in pixels.
    pub frame: (u32, u32),
    /// Empty pixels between frames and around the edge, so frames never
    /// bleed into each other when the game smooths the picture.
    pub gap: u32,
}

/// One frame's place on the sheet. `x`, `y` is the top left corner,
/// counted from the sheet's top left.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cell {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

impl Grid {
    /// A grid for `count` frames. `columns` None picks a nearly square sheet.
    pub fn new(count: u32, columns: Option<u32>, frame: (u32, u32), gap: u32) -> Self {
        let count = count.max(1);
        let columns = columns
            .unwrap_or_else(|| (count as f32).sqrt().ceil() as u32)
            .clamp(1, count);
        Self {
            columns,
            rows: count.div_ceil(columns),
            frame,
            gap,
        }
    }

    /// The whole sheet's size in pixels.
    pub fn size(&self) -> (u32, u32) {
        (
            self.columns * (self.frame.0 + self.gap) + self.gap,
            self.rows * (self.frame.1 + self.gap) + self.gap,
        )
    }

    /// Where frame `i` goes, left to right, then top to bottom.
    pub fn cell(&self, i: u32) -> Cell {
        let (col, row) = (i % self.columns, i / self.columns);
        Cell {
            x: self.gap + col * (self.frame.0 + self.gap),
            y: self.gap + row * (self.frame.1 + self.gap),
            width: self.frame.0,
            height: self.frame.1,
        }
    }
}

/// Lay `frames` (all of `grid.frame` size) onto one sheet.
pub fn pack(frames: &[Image], grid: &Grid) -> Image {
    let (w, h) = grid.size();
    let mut sheet = Image::clear(w, h);
    for (i, f) in frames.iter().enumerate() {
        let c = grid.cell(i as u32);
        sheet.paste(f, c.x, c.y);
    }
    sheet
}

/// The times, in seconds, to draw `count` frames of an animation `length`
/// seconds long. A looping animation leaves out the last moment, because it
/// is the same as the first; one that plays once ends on it.
pub fn frame_times(length: f32, count: u32, looping: bool) -> Vec<f32> {
    let count = count.max(1);
    if count == 1 || length <= 0.0 {
        return vec![0.0; count as usize];
    }
    let steps = if looping { count } else { count - 1 } as f32;
    (0..count).map(|i| length * i as f32 / steps).collect()
}

/// Frames per second that plays `count` frames in `length` seconds.
pub fn playback_fps(length: f32, count: u32, looping: bool) -> f32 {
    let times = frame_times(length, count, looping);
    if count < 2 || length <= 0.0 {
        return 12.0;
    }
    1.0 / (times[1] - times[0])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grids_are_nearly_square_and_fit_every_frame() {
        let g = Grid::new(8, None, (64, 32), 2);
        assert_eq!((g.columns, g.rows), (3, 3));
        assert_eq!(g.size(), (3 * 66 + 2, 3 * 34 + 2));
        let last = g.cell(7);
        assert_eq!((last.x, last.y), (2 + 66, 2 + 2 * 34));
        let row = Grid::new(6, Some(6), (16, 16), 0);
        assert_eq!((row.columns, row.rows, row.size()), (6, 1, (96, 16)));
        // More columns than frames is pointless.
        assert_eq!(Grid::new(3, Some(10), (8, 8), 0).columns, 3);
    }

    #[test]
    fn packing_puts_frames_in_order() {
        let frames: Vec<Image> = (0..3)
            .map(|i| {
                let mut f = Image::clear(2, 2);
                f.pixels = vec![[i as f32 / 4.0, 0.0, 0.0, 1.0]; 4];
                f
            })
            .collect();
        let g = Grid::new(3, Some(2), (2, 2), 1);
        let sheet = pack(&frames, &g);
        assert_eq!((sheet.width, sheet.height), (7, 7));
        assert_eq!(sheet.get(1, 1)[0], 0.0);
        assert_eq!(sheet.get(4, 1)[0], 0.25);
        assert_eq!(sheet.get(1, 4)[0], 0.5);
        // The gaps stay see-through.
        assert_eq!(sheet.get(3, 1)[3], 0.0);
        assert_eq!(sheet.get(4, 4)[3], 0.0);
    }

    #[test]
    fn loops_skip_the_repeated_last_moment() {
        assert_eq!(frame_times(1.0, 4, true), vec![0.0, 0.25, 0.5, 0.75]);
        assert_eq!(frame_times(1.5, 4, false), vec![0.0, 0.5, 1.0, 1.5]);
        assert_eq!(frame_times(2.0, 1, true), vec![0.0]);
        assert!((playback_fps(1.0, 8, true) - 8.0).abs() < 1e-4);
        assert!((playback_fps(1.0, 5, false) - 4.0).abs() < 1e-4);
    }
}
