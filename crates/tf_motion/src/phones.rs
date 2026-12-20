//! The eight phone seats: what each phone last sent, and once a step, its
//! gestures and what happened since the last step.
//!
//! Readings arrive whenever a phone sends them (up to 200 times a second,
//! on the feed's own thread). Play mode reads them once a step with
//! [`Phones::step`], so the rules see one steady value per step and the same
//! input gives the same game. The fastest spin and the biggest jolt since the
//! last step are kept, so a flick between two steps still counts.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use glam::{Quat, Vec2, Vec3};

use crate::feed::{BUTTONS, FeedMessage, RECENTRE_BUTTONS, SEATS, THROW_BUTTONS};
use crate::frame::{angle_axis, facing};
use crate::gestures::{Gestures, Tuning};
use crate::throw::{Throw, ThrowDetector};

/// The phone hub shared by the feed's thread, Play mode and the Phones panel.
pub type SharedPhones = Arc<Mutex<Phones>>;

/// A new, empty hub to share.
pub fn shared() -> SharedPhones {
    Arc::new(Mutex::new(Phones::default()))
}

/// Each seat's colour, the same list as Drop Motion's `SLOT_COLORS`; the
/// phone shows it too.
pub const SEAT_COLOURS: [[u8; 3]; SEATS] = [
    [0xE5, 0x48, 0x4D],
    [0x3E, 0x63, 0xDD],
    [0x30, 0xA4, 0x6C],
    [0xF5, 0xD9, 0x0A],
    [0x8E, 0x4E, 0xC6],
    [0xF7, 0x6B, 0x15],
    [0x12, 0xA5, 0x94],
    [0xD6, 0x40, 0x9F],
];

/// Something a phone did since the last step.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PhoneEvent {
    Joined,
    Left,
    /// A button went down, by its index in [`BUTTONS`].
    Pressed(usize),
    Released(usize),
    /// A swing started, with its strength so far, 0 to 1.
    Swung {
        strength: f32,
    },
    Shaken,
    Threw(Throw),
}

/// One phone's values for one step. Every value is 0 (or the middle) when
/// no phone is in the seat.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reading {
    pub joined: bool,
    pub pretend: bool,
    /// x: leaning right (+) or left (-); y: nose up, or the top edge tipped
    /// toward you (+). Each -1 to 1, with a small still zone.
    pub tilt: Vec2,
    /// Turned like a key, right (+) or left (-), -1 to 1: the roll about the
    /// way the phone points, as Drop Motion's pointer sample reads it.
    pub twist: f32,
    /// Turned right (+) or left (-) like turning your head, -1 to 1.
    pub turn: f32,
    pub turn_degrees: f32,
    /// Where the phone points: 0 to 1 across and up, 0.5 is the middle.
    pub pointer: Vec2,
    /// How fast it spins now, 0 to 1 (1 is a hard swing).
    pub swing_speed: f32,
    pub swinging: bool,
    pub shaking: bool,
    pub buttons: u32,
    /// Left stick x, y, right stick x, y, each -1 to 1.
    pub sticks: [f32; 4],
}

impl Default for Reading {
    fn default() -> Self {
        Self {
            joined: false,
            pretend: false,
            tilt: Vec2::ZERO,
            twist: 0.0,
            turn: 0.0,
            turn_degrees: 0.0,
            pointer: Vec2::splat(0.5),
            swing_speed: 0.0,
            swinging: false,
            shaking: false,
            buttons: 0,
            sticks: [0.0; 4],
        }
    }
}

impl Reading {
    /// Is this button held? `bit` from [`crate::feed::button_bit`].
    pub fn held(&self, bit: u32) -> bool {
        self.buttons & bit != 0
    }
}

/// What every phone did in one step.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PhoneStep {
    pub readings: [Reading; SEATS],
    /// Seat and event, in the order they happened, seat by seat.
    pub events: Vec<(usize, PhoneEvent)>,
}

/// How a pretend phone is held, in degrees.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PretendPose {
    /// Leaning right (+) or left (-); in a Wii-style hold this is also a key twist.
    pub lean_right: f32,
    /// Tipped away from you (+) or toward you (-).
    pub tip_away: f32,
    /// Turned right (+) or left (-), like turning your head.
    pub turn_right: f32,
}

impl PretendPose {
    /// The pose as a turn in the motion frame.
    pub fn turn(&self) -> Quat {
        angle_axis(self.turn_right, Vec3::Y)
            * angle_axis(self.tip_away, Vec3::X)
            * angle_axis(-self.lean_right, Vec3::Z)
    }
}

/// A movement a pretend phone makes over the next few steps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PretendMove {
    Swing,
    Shake,
    /// Hold A, swing, let go.
    Throw,
}

/// One step of a pretend movement: spin in degrees a second, acceleration in
/// g, buttons held.
type Frame = (f32, f32, u32);

#[derive(Clone, Debug, Default)]
struct Pretend {
    pose: PretendPose,
    held: u32,
    script: VecDeque<Frame>,
}

#[derive(Clone, Debug)]
struct Seat {
    joined: bool,
    name: String,
    pretend: Option<Pretend>,
    raw: Quat,
    centre: Quat,
    facing: Quat,
    has_centre: bool,
    accel: Vec3,
    spin: Vec3,
    /// The fastest spin and the acceleration furthest from 1 g since the last step.
    peak_spin: Vec3,
    peak_jolt: Vec3,
    buttons: u32,
    sticks: [f32; 4],
    gestures: Gestures,
    throw: ThrowDetector,
    /// Seconds a pretend phone's buzz has left, for the Phones panel.
    buzz_left: f32,
}

impl Default for Seat {
    fn default() -> Self {
        Self {
            joined: false,
            name: String::new(),
            pretend: None,
            raw: Quat::IDENTITY,
            centre: Quat::IDENTITY,
            facing: Quat::IDENTITY,
            has_centre: false,
            accel: Vec3::NEG_Y,
            spin: Vec3::ZERO,
            peak_spin: Vec3::ZERO,
            peak_jolt: Vec3::NEG_Y,
            buttons: 0,
            sticks: [0.0; 4],
            gestures: Gestures::default(),
            throw: ThrowDetector::default(),
            buzz_left: 0.0,
        }
    }
}

impl Seat {
    /// How the phone has turned since the centre pose, in the player's own
    /// frame. From `DropMotionPlayer.Orientation`.
    fn orientation(&self) -> Quat {
        self.facing.inverse() * self.raw * self.centre.inverse() * self.facing
    }

    fn recentre(&mut self) {
        self.centre = self.raw;
        self.facing = facing(self.raw);
        self.has_centre = true;
    }

    fn set_motion(&mut self, accel: Vec3, spin: Vec3) {
        self.accel = accel;
        self.spin = spin;
        if spin.length() > self.peak_spin.length() {
            self.peak_spin = spin;
        }
        if (accel.length() - 1.0).abs() > (self.peak_jolt.length() - 1.0).abs() {
            self.peak_jolt = accel;
        }
    }
}

/// The eight seats.
#[derive(Clone, Debug)]
pub struct Phones {
    seats: [Seat; SEATS],
    pending: Vec<(usize, PhoneEvent)>,
    outbox: Vec<String>,
    pub tuning: Tuning,
    last: PhoneStep,
}

impl Default for Phones {
    fn default() -> Self {
        Self {
            seats: std::array::from_fn(|_| Seat::default()),
            pending: Vec::new(),
            outbox: Vec::new(),
            tuning: Tuning::default(),
            last: PhoneStep::default(),
        }
    }
}

impl Phones {
    /// Take in one message from Drop Motion.
    pub fn apply(&mut self, message: &FeedMessage) {
        match message {
            FeedMessage::Hello { players, names } => {
                for (i, s) in players.iter().enumerate() {
                    self.join(*s, names.get(i).cloned().unwrap_or_default());
                }
            }
            FeedMessage::Joined { seat, name } => self.join(*seat, name.clone()),
            FeedMessage::Left { seat } => self.leave(*seat),
            FeedMessage::Motion {
                seat,
                accel,
                gyro,
                quat,
            } => {
                if !self.seats[*seat].joined {
                    self.join(*seat, String::new());
                }
                let s = &mut self.seats[*seat];
                if s.pretend.is_some() {
                    return;
                }
                s.set_motion(
                    crate::frame::vec_from_phone(*accel),
                    crate::frame::vec_from_phone(*gyro),
                );
                if let Some(q) = quat {
                    s.raw = crate::frame::quat_from_phone(*q);
                    if !s.has_centre {
                        s.recentre();
                    }
                }
            }
            FeedMessage::Pad {
                seat,
                buttons,
                sticks,
            } => {
                if !self.seats[*seat].joined {
                    self.join(*seat, String::new());
                }
                if self.seats[*seat].pretend.is_none() {
                    self.set_buttons(*seat, *buttons);
                    self.seats[*seat].sticks = *sticks;
                }
            }
        }
    }

    fn join(&mut self, seat: usize, name: String) {
        let Some(s) = self.seats.get_mut(seat) else {
            return;
        };
        let was = s.joined;
        *s = Seat {
            joined: true,
            name,
            ..Seat::default()
        };
        if !was {
            self.pending.push((seat, PhoneEvent::Joined));
        }
    }

    fn leave(&mut self, seat: usize) {
        let Some(s) = self.seats.get_mut(seat) else {
            return;
        };
        let was = s.joined;
        *s = Seat::default();
        if was {
            self.pending.push((seat, PhoneEvent::Left));
        }
    }

    /// Every phone leaves (the feed closed).
    pub fn leave_all(&mut self) {
        for seat in 0..SEATS {
            if self.seats[seat].pretend.is_none() {
                self.leave(seat);
            }
        }
    }

    fn set_buttons(&mut self, seat: usize, buttons: u32) {
        let s = &mut self.seats[seat];
        let down = buttons & !s.buttons;
        let up = s.buttons & !buttons;
        s.buttons = buttons;
        if down & RECENTRE_BUTTONS != 0 {
            s.recentre();
        }
        for (i, _) in BUTTONS.iter().enumerate() {
            if down & (1 << i) != 0 {
                self.pending.push((seat, PhoneEvent::Pressed(i)));
            }
            if up & (1 << i) != 0 {
                self.pending.push((seat, PhoneEvent::Released(i)));
            }
        }
    }

    /// Play is starting: forget what happened before, so rules start fresh.
    /// Phones already in a seat stay, and [`Phones::joined`] lists them.
    pub fn start_play(&mut self) {
        self.pending.clear();
    }

    /// Work out every phone's gestures for one step at `time` seconds, and
    /// hand over what happened since the last step.
    #[allow(clippy::needless_range_loop)] // seat indexes the seats, the readings and the events alike
    pub fn step(&mut self, time: f32, seconds: f32) -> PhoneStep {
        let tuning = self.tuning;
        let mut events = std::mem::take(&mut self.pending);
        let mut readings = [Reading::default(); SEATS];
        for seat in 0..SEATS {
            let mut presses = 0u32;
            if let Some(p) = self.seats[seat].pretend.as_mut() {
                let (spin, g, held) = p.script.pop_front().unwrap_or((0.0, 1.0, p.held));
                let raw = p.pose.turn();
                presses = held;
                let s = &mut self.seats[seat];
                s.raw = raw;
                if !s.has_centre {
                    s.centre = Quat::IDENTITY;
                    s.facing = Quat::IDENTITY;
                    s.has_centre = true;
                }
                // Spin about the phone's right edge, like a forehand.
                s.set_motion(Vec3::new(0.0, -g, 0.0), Vec3::new(spin, 0.0, 0.0));
            }
            if self.seats[seat].pretend.is_some() && presses != self.seats[seat].buttons {
                self.set_buttons(seat, presses);
                events.append(&mut self.pending);
            }
            let s = &mut self.seats[seat];
            s.buzz_left = (s.buzz_left - seconds).max(0.0);
            if !s.joined {
                continue;
            }
            let orientation = s.orientation();
            let was_swinging = s.gestures.swing;
            let was_shaking = s.gestures.shake;
            s.gestures
                .update(orientation, s.peak_jolt, s.peak_spin, time, &tuning);
            let g = &s.gestures;
            if g.swing && !was_swinging {
                events.push((
                    seat,
                    PhoneEvent::Swung {
                        strength: g.swing_strength,
                    },
                ));
            }
            if g.shake && !was_shaking {
                events.push((seat, PhoneEvent::Shaken));
            }
            let held = s.buttons & THROW_BUTTONS != 0;
            if let Some(t) = s.throw.update(held, s.peak_spin, orientation, time) {
                events.push((seat, PhoneEvent::Threw(t)));
            }
            readings[seat] = Reading {
                joined: true,
                pretend: s.pretend.is_some(),
                tilt: g.tilt,
                twist: g.tilt.x,
                turn: g.turn,
                turn_degrees: g.turn_degrees,
                pointer: g.pointer,
                swing_speed: (s.peak_spin.length() / tuning.swing_full_degrees_per_second.max(1.0))
                    .clamp(0.0, 1.0),
                swinging: g.swing,
                shaking: g.shake,
                buttons: s.buttons,
                sticks: s.sticks,
            };
            s.peak_spin = s.spin;
            s.peak_jolt = s.accel;
        }
        events.sort_by_key(|(seat, _)| *seat);
        let step = PhoneStep { readings, events };
        self.last = step.clone();
        step
    }

    /// The last step's readings, for the Phones panel.
    pub fn last_step(&self) -> &PhoneStep {
        &self.last
    }

    /// Seats with a phone in them, in order.
    pub fn joined(&self) -> Vec<usize> {
        (0..SEATS).filter(|s| self.seats[*s].joined).collect()
    }

    pub fn is_joined(&self, seat: usize) -> bool {
        self.seats.get(seat).is_some_and(|s| s.joined)
    }

    /// The name typed on the phone, or "Phone N".
    pub fn name(&self, seat: usize) -> String {
        match self.seats.get(seat) {
            Some(s) if !s.name.trim().is_empty() => s.name.trim().to_owned(),
            _ => format!("Phone {}", seat + 1),
        }
    }

    pub fn is_pretend(&self, seat: usize) -> bool {
        self.seats.get(seat).is_some_and(|s| s.pretend.is_some())
    }

    /// Make the way the phone is held now straight ahead.
    pub fn recentre(&mut self, seat: usize) {
        if let Some(s) = self.seats.get_mut(seat) {
            s.recentre();
        }
    }

    /// Buzz a phone: strength 0 to 1, for up to two seconds. iPhones can't
    /// be buzzed by a web page, so only Android phones feel it.
    pub fn buzz(&mut self, seat: usize, strength: f32, seconds: f32) {
        let Some(s) = self.seats.get_mut(seat) else {
            return;
        };
        if !s.joined {
            return;
        }
        if s.pretend.is_some() {
            s.buzz_left = seconds.clamp(0.0, 2.0);
        } else {
            self.outbox
                .push(crate::feed::rumble(seat, strength, seconds));
        }
    }

    /// Seconds a pretend phone's last buzz has left, for showing it.
    pub fn buzz_left(&self, seat: usize) -> f32 {
        self.seats.get(seat).map_or(0.0, |s| s.buzz_left)
    }

    /// Messages for Drop Motion, oldest first.
    pub fn take_outbox(&mut self) -> Vec<String> {
        std::mem::take(&mut self.outbox)
    }

    /// Put a pretend phone in a seat (taking it from a real one).
    pub fn pretend_join(&mut self, seat: usize) {
        if seat >= SEATS {
            return;
        }
        self.join(seat, format!("Pretend phone {}", seat + 1));
        self.seats[seat].pretend = Some(Pretend::default());
    }

    pub fn pretend_leave(&mut self, seat: usize) {
        if self.is_pretend(seat) {
            self.leave(seat);
        }
    }

    pub fn pretend_pose(&self, seat: usize) -> Option<PretendPose> {
        self.seats.get(seat)?.pretend.as_ref().map(|p| p.pose)
    }

    pub fn set_pretend_pose(&mut self, seat: usize, pose: PretendPose) {
        if let Some(p) = self.seats.get_mut(seat).and_then(|s| s.pretend.as_mut()) {
            p.pose = pose;
        }
    }

    /// Hold a pretend phone's button down, or let it go.
    pub fn pretend_button(&mut self, seat: usize, bit: u32, down: bool) {
        if let Some(p) = self.seats.get_mut(seat).and_then(|s| s.pretend.as_mut()) {
            if down {
                p.held |= bit;
            } else {
                p.held &= !bit;
            }
        }
    }

    /// Make a pretend phone swing, shake or throw over the next steps.
    pub fn pretend_move(&mut self, seat: usize, movement: PretendMove) {
        let Some(p) = self.seats.get_mut(seat).and_then(|s| s.pretend.as_mut()) else {
            return;
        };
        let h = p.held;
        let frames: Vec<Frame> = match movement {
            PretendMove::Swing => [300.0, 700.0, 1000.0, 1000.0, 600.0, 150.0, 0.0]
                .iter()
                .map(|s| (*s, 1.0, h))
                .collect(),
            PretendMove::Shake => (0..18)
                .map(|i| (0.0, if i % 6 == 0 { 3.0 } else { 1.0 }, h))
                .chain((0..45).map(|_| (0.0, 1.0, h)))
                .collect(),
            PretendMove::Throw => {
                let a = h | 1;
                [100.0, 300.0, 600.0, 900.0, 1200.0, 1200.0]
                    .iter()
                    .map(|s| (*s, 1.0, a))
                    .chain([(200.0, 1.0, h), (0.0, 1.0, h)])
                    .collect()
            }
        };
        p.script.extend(frames);
    }
}

/// Seconds as the gestures' clock, from a step count.
pub fn step_time(steps: u64, step_seconds: f32) -> f32 {
    (steps as f64 * f64::from(step_seconds)) as f32
}
