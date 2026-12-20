//! Where this computer spends each frame.
//!
//! The app reads a stopwatch between the parts of a frame and hands the
//! times to [`Profiler::record`]. Times are passed in, so tests need no
//! clock. These times describe TerraForge on this computer, never the game
//! on another device, so they never feed the budget lights.

use std::collections::VecDeque;
use std::time::Instant;

/// The parts of a frame, in the order they happen.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Part {
    /// Camera, brushes and the other tools; the game's own step in Play mode.
    Tools,
    /// Sending changed meshes, pictures and copies to the graphics card.
    Upload,
    /// Recording and handing over the 3D view's drawing.
    Draw,
    /// Pictures and movies being saved (only while one is).
    Saving,
    /// Selection outlines, handles and the strips over the view.
    Overlays,
    /// The panels, the Inspector, menus and everything else egui draws.
    Panels,
}

impl Part {
    pub const ALL: [Part; 6] = [
        Self::Tools,
        Self::Upload,
        Self::Draw,
        Self::Saving,
        Self::Overlays,
        Self::Panels,
    ];
    pub const COUNT: usize = Self::ALL.len();

    pub fn index(self) -> usize {
        Self::ALL.iter().position(|p| *p == self).expect("listed")
    }

    pub fn label(self, playing: bool) -> &'static str {
        match self {
            Self::Tools if playing => "Game step",
            Self::Tools => "Tools and camera",
            Self::Upload => "Sending to the graphics card",
            Self::Draw => "Drawing the 3D view",
            Self::Saving => "Saving pictures",
            Self::Overlays => "Handles and outlines",
            Self::Panels => "Panels and everything else",
        }
    }

    /// For "Most of it was ...".
    pub fn words(self, playing: bool) -> &'static str {
        match self {
            Self::Tools if playing => "the game step (physics, Logic and C#)",
            Self::Tools => "the tools and camera",
            Self::Upload => "sending to the graphics card",
            Self::Draw => "drawing the 3D view",
            Self::Saving => "saving pictures",
            Self::Overlays => "handles and outlines",
            Self::Panels => "the panels and everything else",
        }
    }

    pub fn help(self) -> &'static str {
        match self {
            Self::Tools => {
                "Moving the camera and running the tool under the mouse: brushes, scatter, picking. In Play mode, the game's physics, Logic graphs and C# scripts."
            }
            Self::Upload => {
                "Sending what changed to the graphics card: the ground after a brush stroke, placed objects, materials, plants, water and models."
            }
            Self::Draw => {
                "Telling the graphics card what to draw for the 3D view. The card's own drawing time is the Graphics card row."
            }
            Self::Saving => "Drawing and writing pictures or a movie that is being saved.",
            Self::Overlays => {
                "Drawing selection outlines, handles, joint markers and the strips over the 3D view."
            }
            Self::Panels => {
                "Everything else in the frame: the panels, the Inspector, menus, and egui drawing the interface. Worked out as the frame's whole work time minus the parts above."
            }
        }
    }
}

/// The parts of sending to the graphics card.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum UploadPart {
    Ground,
    Objects,
    Materials,
    Character,
    Plants,
    Water,
    Models,
}

impl UploadPart {
    pub const ALL: [UploadPart; 7] = [
        Self::Ground,
        Self::Objects,
        Self::Materials,
        Self::Character,
        Self::Plants,
        Self::Water,
        Self::Models,
    ];
    pub const COUNT: usize = Self::ALL.len();

    pub fn index(self) -> usize {
        Self::ALL.iter().position(|p| *p == self).expect("listed")
    }

    pub fn words(self) -> &'static str {
        match self {
            Self::Ground => "ground",
            Self::Objects => "objects",
            Self::Materials => "materials",
            Self::Character => "character",
            Self::Plants => "plants",
            Self::Water => "water",
            Self::Models => "models",
        }
    }
}

/// One frame's times, in milliseconds.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FrameTimes {
    /// When the frame was made, in seconds on any steady clock.
    pub at: f64,
    /// The frame's whole work on this computer's processor, from eframe.
    /// None: not known, and the parts are added up instead.
    pub cpu_ms: Option<f32>,
    /// The graphics card's own time for the 3D view, when it can time itself.
    pub gpu_ms: Option<f32>,
    pub parts: [f32; Part::COUNT],
    pub upload: [f32; UploadPart::COUNT],
    pub playing: bool,
    /// What the editor itself drew: (draw calls, triangles).
    pub drew: Option<(u64, u64)>,
}

impl FrameTimes {
    pub fn part(&self, p: Part) -> f32 {
        self.parts[p.index()]
    }

    /// The whole frame's work on this computer.
    pub fn work_ms(&self) -> f32 {
        self.parts.iter().sum()
    }

    /// The part that took longest.
    pub fn biggest(&self) -> Part {
        Part::ALL
            .into_iter()
            .max_by(|a, b| self.part(*a).total_cmp(&self.part(*b)))
            .expect("not empty")
    }

    /// The part of sending to the graphics card that took longest.
    pub fn biggest_upload(&self) -> UploadPart {
        UploadPart::ALL
            .into_iter()
            .max_by(|a, b| self.upload[a.index()].total_cmp(&self.upload[b.index()]))
            .expect("not empty")
    }
}

/// Times one frame's parts: each [`Stopwatch::lap`] gives the milliseconds
/// since the last one.
#[derive(Clone, Copy, Debug)]
pub struct Stopwatch {
    last: Instant,
}

impl Stopwatch {
    pub fn start() -> Self {
        Self {
            last: Instant::now(),
        }
    }

    pub fn lap(&mut self) -> f32 {
        let now = Instant::now();
        let ms = (now - self.last).as_secs_f32() * 1000.0;
        self.last = now;
        ms
    }
}

/// The last second's averages.
#[derive(Clone, Debug, PartialEq)]
pub struct Summary {
    /// Frames made in the last second.
    pub frames: usize,
    /// Average work per frame.
    pub work_ms: f32,
    pub parts: [f32; Part::COUNT],
    pub upload: [f32; UploadPart::COUNT],
    pub gpu_ms: Option<f32>,
    /// Frames a second, only when frames came one after another without
    /// pauses (egui doesn't redraw while nothing changes).
    pub per_second: Option<f32>,
    pub playing: bool,
    pub drew: Option<(u64, u64)>,
}

impl Summary {
    pub fn part(&self, p: Part) -> f32 {
        self.parts[p.index()]
    }

    pub fn biggest(&self) -> Part {
        Part::ALL
            .into_iter()
            .max_by(|a, b| self.part(*a).total_cmp(&self.part(*b)))
            .expect("not empty")
    }
}

/// The last ten seconds of frames.
#[derive(Clone, Debug, Default)]
pub struct Profiler {
    frames: VecDeque<FrameTimes>,
}

impl Profiler {
    /// Frames older than this are dropped.
    pub const KEEP_SECONDS: f64 = 10.0;
    /// The graph shows this much.
    pub const GRAPH_SECONDS: f64 = 4.0;
    /// Never keep more than this many frames, however fast they come.
    const MOST_FRAMES: usize = 2_400;

    /// Add a frame. When eframe gave the whole work time, Panels becomes
    /// what is left once the measured parts are taken away.
    pub fn record(&mut self, mut frame: FrameTimes) {
        if let Some(cpu) = frame.cpu_ms {
            let measured: f32 = Part::ALL
                .into_iter()
                .filter(|p| *p != Part::Panels)
                .map(|p| frame.part(p))
                .sum();
            frame.parts[Part::Panels.index()] = (cpu - measured).max(0.0);
        }
        let now = frame.at;
        self.frames.push_back(frame);
        while self
            .frames
            .front()
            .is_some_and(|f| f.at < now - Self::KEEP_SECONDS)
            || self.frames.len() > Self::MOST_FRAMES
        {
            self.frames.pop_front();
        }
    }

    pub fn is_empty(&self) -> bool {
        self.frames.is_empty()
    }

    /// When the newest frame was made.
    pub fn last_at(&self) -> Option<f64> {
        self.frames.back().map(|f| f.at)
    }

    /// The last second's averages, or, when nothing has been drawn for a
    /// while (egui only draws when something changes), the second before
    /// the newest frame. True when it is that older second.
    pub fn recent_summary(&self, now: f64) -> Option<(Summary, bool)> {
        if let Some(s) = self.summary(now) {
            return Some((s, false));
        }
        self.summary(self.last_at()?).map(|s| (s, true))
    }

    fn since(&self, now: f64, seconds: f64) -> impl Iterator<Item = &FrameTimes> {
        self.frames.iter().filter(move |f| f.at > now - seconds)
    }

    /// Averages over the last second. None when no frame came in it.
    pub fn summary(&self, now: f64) -> Option<Summary> {
        let recent: Vec<&FrameTimes> = self.since(now, 1.0).collect();
        let last = *recent.last()?;
        let n = recent.len() as f32;
        let mut parts = [0.0; Part::COUNT];
        let mut upload = [0.0; UploadPart::COUNT];
        for f in &recent {
            for (sum, v) in parts.iter_mut().zip(f.parts) {
                *sum += v / n;
            }
            for (sum, v) in upload.iter_mut().zip(f.upload) {
                *sum += v / n;
            }
        }
        let gpu: Vec<f32> = recent.iter().filter_map(|f| f.gpu_ms).collect();
        let gpu_ms = (!gpu.is_empty()).then(|| gpu.iter().sum::<f32>() / gpu.len() as f32);
        // Steady: every gap under a tenth of a second.
        let steady = recent.len() >= 10 && recent.windows(2).all(|w| w[1].at - w[0].at < 0.1);
        let per_second = steady.then(|| {
            let span = (last.at - recent[0].at) as f32;
            if span > 0.0 {
                (recent.len() - 1) as f32 / span
            } else {
                0.0
            }
        });
        Some(Summary {
            frames: recent.len(),
            work_ms: parts.iter().sum(),
            parts,
            upload,
            gpu_ms,
            per_second,
            playing: last.playing,
            drew: last.drew,
        })
    }

    /// The slowest frame in the last ten seconds and how many seconds ago it was.
    pub fn slowest(&self, now: f64) -> Option<(f64, &FrameTimes)> {
        self.since(now, Self::KEEP_SECONDS)
            .max_by(|a, b| a.work_ms().total_cmp(&b.work_ms()))
            .map(|f| ((now - f.at).max(0.0), f))
    }

    /// (seconds ago, work in ms) for each frame of the last four seconds, oldest first.
    pub fn graph(&self, now: f64) -> Vec<(f64, f32)> {
        self.since(now, Self::GRAPH_SECONDS)
            .map(|f| ((now - f.at).max(0.0), f.work_ms()))
            .collect()
    }

    /// A plain-text summary, for Copy report.
    pub fn report(&self, now: f64) -> String {
        let mut out = String::from("TerraForge frame report (this computer)\n");
        let Some(s) = self.summary(now) else {
            out.push_str("No frames in the last second.\n");
            return out;
        };
        out.push_str(&format!(
            "Last second: {} {}, {:.1} ms of work a frame",
            s.frames,
            if s.frames == 1 { "frame" } else { "frames" },
            s.work_ms
        ));
        if let Some(fps) = s.per_second {
            out.push_str(&format!(", about {fps:.0} a second"));
        }
        out.push('\n');
        for p in Part::ALL {
            out.push_str(&format!("  {}: {:.2} ms\n", p.label(s.playing), s.part(p)));
            if p == Part::Upload {
                for u in UploadPart::ALL {
                    out.push_str(&format!(
                        "    {}: {:.2} ms\n",
                        u.words(),
                        s.upload[u.index()]
                    ));
                }
            }
        }
        match s.gpu_ms {
            Some(g) => out.push_str(&format!("  Graphics card: {g:.2} ms\n")),
            None => out.push_str("  Graphics card: not measured on this card\n"),
        }
        if let Some((calls, tris)) = s.drew {
            out.push_str(&format!(
                "  The editor drew {} draw calls and {} triangles\n",
                crate::thousands(calls),
                crate::thousands(tris)
            ));
        }
        if let Some((ago, f)) = self.slowest(now) {
            let big = f.biggest();
            out.push_str(&format!(
                "Slowest frame in the last 10 seconds, {ago:.0} s ago: {:.1} ms, most of it {} ({:.1} ms)\n",
                f.work_ms(),
                big.words(f.playing),
                f.part(big)
            ));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(at: f64, tools: f32, upload: f32, draw: f32, cpu: Option<f32>) -> FrameTimes {
        let mut f = FrameTimes {
            at,
            cpu_ms: cpu,
            ..Default::default()
        };
        f.parts[Part::Tools.index()] = tools;
        f.parts[Part::Upload.index()] = upload;
        f.parts[Part::Draw.index()] = draw;
        f.upload[UploadPart::Ground.index()] = upload;
        f
    }

    #[test]
    fn panels_are_what_is_left_of_the_whole() {
        let mut p = Profiler::default();
        p.record(frame(1.0, 2.0, 3.0, 4.0, Some(14.0)));
        let s = p.summary(1.0).unwrap();
        assert_eq!(s.part(Part::Panels), 5.0);
        assert_eq!(s.work_ms, 14.0);
        // Never below zero, when eframe's time is shorter than the parts.
        p.record(frame(1.01, 2.0, 3.0, 4.0, Some(5.0)));
        assert_eq!(p.slowest(1.01).unwrap().1.part(Part::Panels), 5.0);
    }

    #[test]
    fn averages_cover_only_the_last_second() {
        let mut p = Profiler::default();
        p.record(frame(0.0, 100.0, 0.0, 0.0, None));
        p.record(frame(1.5, 2.0, 0.0, 0.0, None));
        p.record(frame(2.0, 4.0, 0.0, 0.0, None));
        let s = p.summary(2.0).unwrap();
        assert_eq!(s.frames, 2);
        assert_eq!(s.part(Part::Tools), 3.0);
        assert_eq!(s.per_second, None, "two frames are not steady");
        assert!(p.summary(10.0).is_none());
    }

    #[test]
    fn an_idle_editor_still_shows_its_last_frames() {
        let mut p = Profiler::default();
        p.record(frame(2.0, 4.0, 0.0, 0.0, None));
        assert!(p.summary(30.0).is_none());
        let (s, idle) = p.recent_summary(30.0).unwrap();
        assert!(idle);
        assert_eq!(s.work_ms, 4.0);
        assert!(!p.recent_summary(2.5).unwrap().1);
    }

    #[test]
    fn steady_frames_give_frames_a_second() {
        let mut p = Profiler::default();
        for i in 0..=60 {
            p.record(frame(i as f64 / 60.0 + 5.0, 1.0, 1.0, 1.0, None));
        }
        let s = p.summary(6.0).unwrap();
        assert!((s.per_second.unwrap() - 60.0).abs() < 1.0);
    }

    #[test]
    fn slowest_moment_and_its_biggest_part() {
        let mut p = Profiler::default();
        p.record(frame(1.0, 1.0, 1.0, 1.0, None));
        p.record(frame(2.0, 1.0, 31.0, 4.0, None));
        p.record(frame(5.0, 1.0, 1.0, 1.0, None));
        let (ago, f) = p.slowest(5.0).unwrap();
        assert_eq!(ago, 3.0);
        assert_eq!(f.work_ms(), 36.0);
        assert_eq!(f.biggest(), Part::Upload);
        assert_eq!(f.biggest_upload(), UploadPart::Ground);
        // After ten seconds it is forgotten.
        p.record(frame(13.0, 1.0, 1.0, 1.0, None));
        assert_eq!(p.slowest(13.0).unwrap().1.work_ms(), 3.0);
    }

    #[test]
    fn graph_shows_four_seconds() {
        let mut p = Profiler::default();
        for i in 0..10 {
            p.record(frame(i as f64, 1.0, 0.0, 0.0, None));
        }
        let g = p.graph(9.0);
        assert_eq!(g.len(), 4);
        assert_eq!(g[0].0, 3.0);
        assert_eq!(g[3].0, 0.0);
    }

    #[test]
    fn report_reads_plainly() {
        let mut p = Profiler::default();
        let mut f = frame(1.0, 2.0, 3.0, 4.0, Some(14.0));
        f.gpu_ms = Some(6.1);
        f.drew = Some((412, 2_100_000));
        p.record(f);
        let r = p.report(1.0);
        assert!(r.contains("1 frame, 14.0 ms of work a frame"));
        assert!(r.contains("Sending to the graphics card: 3.00 ms"));
        assert!(r.contains("ground: 3.00 ms"));
        assert!(r.contains("Graphics card: 6.10 ms"));
        assert!(r.contains("412 draw calls and 2,100,000 triangles"));
        assert!(r.contains("most of it the panels and everything else"));
    }
}
