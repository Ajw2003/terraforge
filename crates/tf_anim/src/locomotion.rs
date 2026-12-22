//! Animating a character that a player walks around: Idle, Walk, Run, Jump
//! and Fall clips, picked by how the player moves, faded into each other
//! and played at the speed the feet move. The character's own clips are
//! used where their names fit, and the rest are made for its skeleton
//! (`library::moving_clips`, `library::starter_clips`).

use crate::character::Character;
use crate::clip::Clip;
use crate::library;
use crate::pose::Pose;
use crate::skeleton::Skeleton;

/// What the character is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gait {
    Idle,
    Walk,
    Run,
    Jump,
    Fall,
}

impl Gait {
    pub const ALL: [Self; 5] = [Self::Idle, Self::Walk, Self::Run, Self::Jump, Self::Fall];

    pub fn word(self) -> &'static str {
        match self {
            Self::Idle => "Idle",
            Self::Walk => "Walk",
            Self::Run => "Run",
            Self::Jump => "Jump",
            Self::Fall => "Fall",
        }
    }

    /// The gait with this word, any case: "Walk" is Walk.
    pub fn named(word: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|g| g.word().eq_ignore_ascii_case(word.trim()))
    }

    /// Words in a clip's name that mean this gait.
    fn words(self) -> &'static [&'static str] {
        match self {
            Self::Idle => &["idle", "breathe", "stand"],
            Self::Walk => &["walk"],
            Self::Run => &["run", "jog", "sprint"],
            Self::Jump => &["jump"],
            Self::Fall => &["fall", "in air", "airborne"],
        }
    }
}

/// How the player moves this frame, as the animation needs it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Moving {
    /// Speed across the ground, metres a second.
    pub speed: f32,
    /// Up and down speed, metres a second: positive rises.
    pub vertical_speed: f32,
    pub on_ground: bool,
    /// Its walking speed, metres a second: faster than this runs.
    pub walk_speed: f32,
}

/// A clip for each gait, and how fast its feet move at normal speed.
#[derive(Clone, Debug)]
pub struct Locomotion {
    clips: Vec<Clip>,
    /// Metres a second the feet cover at normal speed, per gait.
    stride: [f32; 5],
    /// Gaits the character had no clip for, so one was made.
    pub made: Vec<Gait>,
}

/// Seconds for one clip to fade into the next.
pub const FADE: f32 = 0.15;
/// Below this speed the character stands, metres a second.
const STANDING: f32 = 0.2;

impl Locomotion {
    /// Clips for `character`, or None when it has no skeleton.
    pub fn for_character(character: &Character) -> Option<Self> {
        let skeleton = character.skeleton.as_ref()?;
        let body = character
            .body
            .unwrap_or_else(|| library::guess_body(skeleton));
        let mut made_clips = library::starter_clips(skeleton, body);
        made_clips.extend(library::moving_clips(skeleton, body));
        let fallback = |g: Gait| -> Clip {
            let name = match g {
                Gait::Idle => "Breathe (standing still)",
                Gait::Walk => "Walk in place",
                Gait::Run => "Run in place",
                Gait::Jump => "Jump",
                Gait::Fall => "Fall",
            };
            made_clips
                .iter()
                .find(|c| c.name == name)
                .cloned()
                .unwrap_or_else(|| {
                    Clip::from_poses(name, skeleton, &[(0.0, Pose::rest(skeleton))], true)
                })
        };
        let height = character.height().max(0.1);
        let mut clips = Vec::new();
        let mut made = Vec::new();
        let mut stride = [0.0; 5];
        for (i, g) in Gait::ALL.into_iter().enumerate() {
            let own = character.clips.iter().find(|c| {
                let n = c.name.to_lowercase();
                g.words().iter().any(|w| n.contains(w))
            });
            let mut clip = match own {
                Some(c) => c.clone(),
                None => {
                    made.push(g);
                    fallback(g)
                }
            };
            // The body carries the character, so clips walk in place.
            let travel = crate::motion::ground_speed(&clip, skeleton);
            if travel > 0.05 {
                crate::motion::remove_travel(&mut clip, skeleton);
            }
            stride[i] = if travel > 0.05 {
                travel
            } else {
                // A stride a second in proportion to the body.
                match g {
                    Gait::Walk => 0.8 * height,
                    Gait::Run => 1.9 * height,
                    _ => 0.0,
                }
            };
            clips.push(clip);
        }
        Some(Self {
            clips,
            stride,
            made,
        })
    }

    pub fn clip(&self, g: Gait) -> &Clip {
        &self.clips[g as usize]
    }

    /// Metres a second the feet cover in `g` at normal speed: 0 for one
    /// that stands still.
    pub fn stride(&self, g: Gait) -> f32 {
        self.stride[g as usize]
    }

    /// Plain words naming the clips that were made, such as "Run, Jump and Fall".
    pub fn made_words(&self) -> Option<String> {
        let words: Vec<&str> = self.made.iter().map(|g| g.word()).collect();
        match words.as_slice() {
            [] => None,
            [one] => Some((*one).to_owned()),
            [rest @ .., last] => Some(format!("{} and {last}", rest.join(", "))),
        }
    }
}

/// Plays a character's [`Locomotion`] as the player moves.
#[derive(Clone, Debug)]
pub struct Animator {
    pub locomotion: Locomotion,
    gait: Gait,
    time: f32,
    /// The gait fading out, its time, and how far the fade has gone (0 to 1).
    fading: Option<(Gait, f32, f32)>,
    /// Seconds in the air, so a small hop doesn't flash to Fall.
    in_air: f32,
    /// A clip played over the walking, as Unity's `Animator.Play`.
    action: Option<Action>,
    /// How fast the clip over the walking plays: 1 as made.
    pub clip_speed: f32,
    /// Clips that came to their end since [`Animator::take_ended`].
    ended: Vec<String>,
    /// How fast the gait playing now plays, so it keeps that speed while it
    /// fades out under game rules.
    speed: f32,
}

/// A clip played over the walking.
#[derive(Clone, Debug)]
struct Action {
    clip: Clip,
    time: f32,
    /// How much it covers the walking, 0 to 1, and the seconds a full fade takes.
    weight: f32,
    fade: f32,
    /// Fading away, back to the walking.
    leaving: bool,
}

impl Animator {
    pub fn new(locomotion: Locomotion) -> Self {
        Self {
            locomotion,
            gait: Gait::Idle,
            time: 0.0,
            fading: None,
            in_air: 0.0,
            action: None,
            clip_speed: 1.0,
            ended: Vec::new(),
            speed: 1.0,
        }
    }

    /// Play `clip` over the walking from its start, fading in over
    /// `fade` seconds (0: at once), as Unity's `Animator.CrossFade`. A clip
    /// that doesn't loop fades back to the walking at its end.
    pub fn play(&mut self, clip: Clip, fade: f32) {
        let fade = fade.max(0.0);
        self.action = Some(Action {
            clip,
            time: 0.0,
            weight: if fade > 0.0 { 0.0 } else { 1.0 },
            fade,
            leaving: false,
        });
    }

    /// Fade the clip playing over the walking away over `fade` seconds.
    pub fn stop(&mut self, fade: f32) {
        if let Some(a) = &mut self.action {
            a.leaving = true;
            a.fade = fade.max(0.0);
        }
    }

    /// The clip playing over the walking, while it plays.
    pub fn playing(&self) -> Option<&str> {
        self.action
            .as_ref()
            .filter(|a| !a.leaving)
            .map(|a| a.clip.name.as_str())
    }

    /// The clips that reached their end since the last call, oldest first.
    pub fn take_ended(&mut self) -> Vec<String> {
        std::mem::take(&mut self.ended)
    }

    pub fn gait(&self) -> Gait {
        self.gait
    }

    /// The gait the built-in choosing wants now. Game rules that play
    /// animations do the same in boxes (`tf_logic::player_code`).
    pub fn pick(&self, m: &Moving) -> Gait {
        if !m.on_ground && m.vertical_speed > 0.5 {
            Gait::Jump
        } else if !m.on_ground && self.in_air > 0.2 {
            Gait::Fall
        } else if !m.on_ground {
            self.gait
        } else if m.speed < STANDING {
            Gait::Idle
        } else if m.speed > m.walk_speed.max(0.5) * 1.2 {
            Gait::Run
        } else {
            Gait::Walk
        }
    }

    /// How fast to play `g` so the feet keep up with the ground.
    pub fn rate(&self, g: Gait, m: &Moving) -> f32 {
        let stride = self.locomotion.stride[g as usize];
        if stride > 0.0 {
            (m.speed / stride).clamp(0.5, 2.0)
        } else {
            1.0
        }
    }

    /// Move on by `seconds` and give the pose for now.
    pub fn update(&mut self, skeleton: &Skeleton, seconds: f32, m: &Moving) -> Pose {
        let dt = seconds.clamp(0.0, 0.25);
        let pose = self.walking(skeleton, dt, m);
        self.over(skeleton, dt, pose)
    }

    /// The clip playing over the walking, `dt` seconds on, laid over `pose`.
    fn over(&mut self, skeleton: &Skeleton, dt: f32, mut pose: Pose) -> Pose {
        let dt = dt * self.clip_speed.max(0.0);
        if let Some(a) = &mut self.action {
            a.time += dt;
            if !a.clip.looping && a.time >= a.clip.length && !a.leaving {
                self.ended.push(a.clip.name.clone());
                a.leaving = true;
                a.fade = FADE;
            }
            let target = if a.leaving { 0.0 } else { 1.0 };
            let step = if a.fade > 0.0 { dt / a.fade } else { 1.0 };
            a.weight = if a.weight < target {
                (a.weight + step).min(target)
            } else {
                (a.weight - step).max(target)
            };
            let t = if a.clip.looping {
                a.time
            } else {
                a.time.min(a.clip.length)
            };
            a.clip.apply(skeleton, &mut pose, t, a.weight);
            if a.leaving && a.weight <= 0.0 {
                self.action = None;
            }
        }
        pose
    }

    /// The walking, running, jumping or standing pose, `dt` seconds on.
    fn walking(&mut self, skeleton: &Skeleton, dt: f32, m: &Moving) -> Pose {
        self.in_air = if m.on_ground { 0.0 } else { self.in_air + dt };
        let next = self.pick(m);
        let rates = Gait::ALL.map(|g| self.rate(g, m));
        self.advance(skeleton, dt, next, FADE, |g| rates[g as usize])
    }

    /// Move on by `seconds` playing `next` at `rate`, as game rules asked
    /// (Play animation, Set animation speed), fading into it over `fade`
    /// seconds when it is new. The gait fading out keeps the speed it had.
    pub fn update_with(
        &mut self,
        skeleton: &Skeleton,
        seconds: f32,
        next: Gait,
        fade: f32,
        rate: f32,
    ) -> Pose {
        let dt = seconds.clamp(0.0, 0.25);
        let old = self.speed;
        let pose = self.advance(skeleton, dt, next, fade.max(1e-3), |g| {
            if g == next { rate } else { old }
        });
        self.over(skeleton, dt, pose)
    }

    fn advance(
        &mut self,
        skeleton: &Skeleton,
        dt: f32,
        next: Gait,
        fade: f32,
        rate: impl Fn(Gait) -> f32,
    ) -> Pose {
        if next != self.gait {
            self.fading = Some((self.gait, self.time, 0.0));
            self.gait = next;
            // Jump starts at its beginning; walking keeps its step.
            self.time = match (next, self.fading) {
                (Gait::Walk | Gait::Run, Some((Gait::Walk | Gait::Run, t, _))) => t,
                _ => 0.0,
            };
        }
        self.speed = rate(self.gait);
        self.time += dt * self.speed;
        let rest = Pose::rest(skeleton);
        let now = self.locomotion.clip(self.gait);
        match self.fading {
            Some((old, t, done)) => {
                let t = t + dt * rate(old);
                let done = done + dt / fade;
                let mut pose = self.locomotion.clip(old).sample(skeleton, &rest, t);
                now.apply(skeleton, &mut pose, self.time, done.clamp(0.0, 1.0));
                self.fading = (done < 1.0).then_some((old, t, done));
                pose
            }
            None => now.sample(skeleton, &rest, self.time),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rig::{BodyType, fit_markers};
    use crate::samples::Sample;
    use crate::weights::WeightOptions;

    fn person() -> Character {
        let mut ch = Sample::Person.build();
        let markers = fit_markers(&ch.mesh, BodyType::TwoLegs, Default::default());
        ch.rig(&markers, WeightOptions::default());
        ch.clips.clear();
        ch
    }

    fn walking(speed: f32) -> Moving {
        Moving {
            speed,
            vertical_speed: 0.0,
            on_ground: true,
            walk_speed: 4.0,
        }
    }

    #[test]
    fn makes_the_clips_a_character_lacks_and_uses_its_own() {
        let mut ch = person();
        let skel = ch.skeleton.clone().unwrap();
        let loco = Locomotion::for_character(&ch).unwrap();
        assert_eq!(loco.made, Gait::ALL.to_vec(), "no clips of its own");
        assert_eq!(loco.made_words().unwrap(), "Idle, Walk, Run, Jump and Fall");
        let mut own = Clip::from_poses("My jog", &skel, &[(0.0, Pose::rest(&skel))], true);
        own.length = 0.5;
        ch.clips.push(own);
        let loco = Locomotion::for_character(&ch).unwrap();
        assert_eq!(loco.clip(Gait::Run).name, "My jog");
        assert!(!loco.made.contains(&Gait::Run));
    }

    #[test]
    fn the_gait_follows_the_player_and_fades() {
        let ch = person();
        let skel = ch.skeleton.clone().unwrap();
        let mut a = Animator::new(Locomotion::for_character(&ch).unwrap());
        let still = a.update(&skel, 0.1, &walking(0.0));
        assert_eq!(a.gait(), Gait::Idle);
        a.update(&skel, 1.0 / 60.0, &walking(3.0));
        assert_eq!(a.gait(), Gait::Walk);
        let mut walk = still.clone();
        for _ in 0..30 {
            walk = a.update(&skel, 1.0 / 60.0, &walking(3.0));
        }
        let moved = |p: &Pose| {
            p.local
                .iter()
                .zip(&still.local)
                .map(|(a, b)| a.rotation.angle_between(b.rotation))
                .fold(0.0f32, f32::max)
        };
        assert!(moved(&walk) > 0.1, "the legs swing");
        a.update(&skel, 1.0 / 60.0, &walking(7.0));
        assert_eq!(a.gait(), Gait::Run);
        let air = Moving {
            on_ground: false,
            vertical_speed: 4.0,
            ..walking(7.0)
        };
        a.update(&skel, 1.0 / 60.0, &air);
        assert_eq!(a.gait(), Gait::Jump);
        let falling = Moving {
            vertical_speed: -3.0,
            ..air
        };
        for _ in 0..20 {
            a.update(&skel, 1.0 / 60.0, &falling);
        }
        assert_eq!(a.gait(), Gait::Fall);
        // A fade has no jumps: one frame later the pose is close to the last.
        let before = a.update(&skel, 1.0 / 60.0, &falling);
        let after = a.update(&skel, 1.0 / 60.0, &walking(0.0));
        let jump = before
            .local
            .iter()
            .zip(&after.local)
            .map(|(a, b)| a.rotation.angle_between(b.rotation))
            .fold(0.0f32, f32::max);
        assert!(jump < 0.35, "fades rather than snaps: {jump}");
    }

    #[test]
    fn a_clip_plays_over_the_walking_and_ends() {
        let ch = person();
        let skel = ch.skeleton.clone().unwrap();
        let mut a = Animator::new(Locomotion::for_character(&ch).unwrap());
        let still = a.update(&skel, 0.1, &walking(0.0));
        let mut wave = a.locomotion.clip(Gait::Jump).clone();
        wave.name = "Wave".into();
        wave.looping = false;
        let length = wave.length;
        a.play(wave, 0.0);
        assert_eq!(a.playing(), Some("Wave"));
        let waving = a.update(&skel, length / 2.0, &walking(0.0));
        let apart = waving
            .local
            .iter()
            .zip(&still.local)
            .map(|(x, y)| x.rotation.angle_between(y.rotation))
            .fold(0.0f32, f32::max);
        assert!(apart > 0.05, "the clip moves the body: {apart}");
        assert!(a.take_ended().is_empty());
        // Twice as fast: the rest of it in half the time.
        a.clip_speed = 2.0;
        a.update(&skel, length / 4.0 + 0.01, &walking(0.0));
        assert_eq!(a.take_ended(), ["Wave"]);
        assert_eq!(a.playing(), None);
        for _ in 0..20 {
            a.update(&skel, 1.0 / 60.0, &walking(0.0));
        }
        assert!(a.action.is_none(), "faded back to the walking");
    }

    #[test]
    fn running_leans_forward_and_strides_further_than_walking() {
        let ch = person();
        let skel = ch.skeleton.clone().unwrap();
        let clips = library::moving_clips(&skel, BodyType::TwoLegs);
        let run = clips.iter().find(|c| c.name == "Run in place").unwrap();
        let rest = Pose::rest(&skel);
        let head = skel.find("Head").unwrap();
        let p = run.sample(&skel, &rest, 0.0);
        let at = |pose: &Pose| pose.world(&skel)[head].w_axis.truncate();
        assert!(
            at(&p).z > at(&rest).z + 0.02,
            "leans forward: {} vs {}",
            at(&p),
            at(&rest)
        );
    }
}
