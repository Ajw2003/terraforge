//! Promises: every setting people can change says what it does (in its
//! hover note or help line), and a promise check proves it does that in
//! Play mode, end to end: the setting is changed with the Inspector's own
//! controls, Play is pressed, the game runs, and what happens is measured.
//!
//! A setting that is offered but has no check fails the build or the tests:
//!
//! - every field of a settings struct and every option of a settings enum is
//!   listed here with an exhaustive `match` or pattern, so a new one doesn't
//!   build until its promise is written;
//! - [`tests::every_control_has_a_promise`] opens each section on screen
//!   and fails for any control whose words no promise names.
//!
//! How to add one, and what this can't catch: docs/PROMISES.md.
//! Nothing here is built into the app; the module is `cfg(test)`.

pub mod logic;
pub mod physics;
pub mod play;
pub mod stage;
#[cfg(test)]
mod tests;
pub mod things;
pub mod values;

/// One thing a setting says it does, and how that is checked.
pub struct Promise {
    /// Where people find the setting.
    pub place: &'static str,
    /// The words on its control, as on screen ("Pushed by physics"). Empty
    /// for a promise about a whole section.
    pub control: &'static str,
    /// What it is set on, when that matters ("a Model-mode model").
    pub on: &'static str,
    /// What it says it does, in the words people read.
    pub says: &'static str,
    pub keep: Keep,
}

pub enum Keep {
    /// Plays the game and returns why the promise was broken, if it was.
    Check(Box<dyn Fn() -> stage::R + Send + Sync>),
    /// Offered but not done in Play yet, with the reason. Every one is
    /// printed on every run, so they stay in view until they are done.
    NotYet(&'static str),
    /// Checked, and known to be broken today, with what is wrong. The check
    /// still runs on every pull request: while it fails it is printed, not
    /// failed on; once it passes the tests fail until it is moved back to
    /// `Check`, so a fixed promise can't quietly break again. Adding one is
    /// a change people see in review.
    #[allow(dead_code)] // none today: every promise found broken has been fixed
    KnownBroken(Box<dyn Fn() -> stage::R + Send + Sync>, &'static str),
}

impl Promise {
    /// One line naming it: `Inspector > Physics > Moves: "Pushed by physics" on a Model-mode model`.
    pub fn name(&self) -> String {
        let mut s = self.place.to_owned();
        if !self.control.is_empty() {
            s.push_str(&format!(": \"{}\"", self.control));
        }
        if !self.on.is_empty() {
            s.push_str(&format!(" on {}", self.on));
        }
        s
    }
}

/// Every promise.
pub fn all() -> Vec<Promise> {
    let mut v = physics::promises();
    v.extend(play::promises());
    v.extend(logic::promises());
    v
}
