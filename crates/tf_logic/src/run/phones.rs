//! The Phones shelf in the running game: reading the phones once a step,
//! starting chains when a phone joins, swings, shakes, throws or has a button
//! pressed, the phone values, and Buzz and Recentre. The phones themselves
//! (Drop Motion's feed, the gestures, pretend phones) are in `tf_motion`.

use tf_graph::{Graph, NodeId};
use tf_motion::{BUTTONS, PhoneEvent, PhoneStep, Reading, SEATS, SharedPhones, button_bit};
use tf_physics::STEP;

use super::{Game, LogicError, Task};
use crate::node::{LogicNode, Value};
use crate::vocab::Op;

impl Game {
    /// Play with these phones. Phones already joined stay joined, and
    /// When a phone joins runs for each of them on the first step.
    pub fn set_phones(&mut self, phones: SharedPhones) {
        if let Ok(mut p) = phones.lock() {
            p.start_play();
        }
        self.phones = Some(phones);
    }

    /// Every phone's values this step, and what they did.
    pub fn phone_step(&self) -> &PhoneStep {
        &self.phone_step
    }

    /// Read the phones once for this step.
    pub(super) fn read_phones(&mut self, first: bool) -> Vec<(usize, PhoneEvent)> {
        let Some(phones) = &self.phones else {
            return Vec::new();
        };
        let time = self.world.clock.seconds() as f32;
        let Ok(mut p) = phones.lock() else {
            return Vec::new();
        };
        let mut step = p.step(time, STEP);
        drop(p);
        if first {
            // Phones that joined before play started join now, for the rules.
            let mut joins: Vec<(usize, PhoneEvent)> = (0..SEATS)
                .filter(|s| step.readings[*s].joined)
                .filter(|s| !step.events.contains(&(*s, PhoneEvent::Joined)))
                .map(|s| (s, PhoneEvent::Joined))
                .collect();
            joins.append(&mut step.events);
            step.events = joins;
        }
        let events = step.events.clone();
        self.phone_step = step;
        events
    }

    fn reading(&self, seat: usize) -> Reading {
        self.phone_step.readings[seat]
    }

    /// The phone number on input `pin`, as a seat 0 to 7.
    fn seat(
        &mut self,
        graph: &Graph<LogicNode>,
        task: &Task,
        node: NodeId,
        pin: usize,
        runs: &mut usize,
    ) -> Result<usize, LogicError> {
        let n = self.input(graph, task, node, pin, runs)?.number().round();
        if (1.0..=SEATS as f32).contains(&n) {
            Ok(n as usize - 1)
        } else {
            Err(self.error_at(
                graph,
                task,
                node,
                format!(
                    "there is no phone {}. Phones are numbered 1 to {SEATS}.",
                    crate::node::trim(n)
                ),
            ))
        }
    }

    pub(super) fn buzz(&mut self, seat: usize, strength: f32, seconds: f32) {
        if let Some(Ok(mut p)) = self.phones.as_ref().map(|p| p.lock()) {
            p.buzz(seat, strength, seconds);
        }
    }

    pub(super) fn recentre(&mut self, seat: usize) {
        if let Some(Ok(mut p)) = self.phones.as_ref().map(|p| p.lock()) {
            p.recentre(seat);
        }
    }

    /// Buzz phone and Recentre phone.
    pub(super) fn phone_action(
        &mut self,
        graph: &Graph<LogicNode>,
        task: &Task,
        id: NodeId,
        runs: &mut usize,
    ) -> Result<(), LogicError> {
        let op = graph.node(id).map(|n| n.kind.op);
        let seat = self.seat(graph, task, id, 1, runs)?;
        match op {
            Some(Op::BuzzPhone) => {
                let strength = self.input(graph, task, id, 2, runs)?.number();
                let seconds = self.input(graph, task, id, 3, runs)?.number();
                self.buzz(seat, strength, seconds);
            }
            Some(Op::RecentrePhone) => self.recentre(seat),
            _ => {}
        }
        Ok(())
    }

    /// What a Phones value box gives on output `pin`.
    pub(super) fn phone_value(
        &mut self,
        graph: &Graph<LogicNode>,
        task: &Task,
        node: NodeId,
        pin: usize,
        runs: &mut usize,
    ) -> Result<Value, LogicError> {
        let Some(n) = graph.node(node) else {
            return Ok(Value::Number(0.0));
        };
        let k = n.kind.clone();
        if k.op == Op::PhonesJoined {
            let count = self.phone_step.readings.iter().filter(|r| r.joined).count();
            return Ok(Value::Number(count as f32));
        }
        let seat = self.seat(graph, task, node, 0, runs)?;
        let r = self.reading(seat);
        Ok(match (k.op, pin) {
            (Op::PhoneTilt, 0) => {
                let speed = self.input(graph, task, node, 1, runs)?.number();
                step_move(r.tilt.x, -r.tilt.y, speed)
            }
            (Op::PhoneTilt, 1) => Value::Number(r.tilt.x),
            (Op::PhoneTilt, _) => Value::Number(-r.tilt.y),
            (Op::PhoneTwist, _) => Value::Number(r.twist),
            (Op::PhoneTurn, 0) => Value::Number(r.turn),
            (Op::PhoneTurn, _) => Value::Number(r.turn_degrees),
            (Op::PhonePointer, 0) => Value::Number(r.pointer.x),
            (Op::PhonePointer, _) => Value::Number(r.pointer.y),
            (Op::PhoneSwingSpeed, 0) => Value::Number(r.swing_speed),
            (Op::PhoneSwingSpeed, _) => Value::YesNo(r.swinging),
            (Op::PhoneStick, 0) => {
                let speed = self.input(graph, task, node, 1, runs)?.number();
                step_move(r.sticks[0], r.sticks[1], speed)
            }
            (Op::PhoneStick, 1) => Value::Number(r.sticks[0]),
            (Op::PhoneStick, _) => Value::Number(r.sticks[1]),
            (Op::PhoneButtonHeld, _) => {
                Value::YesNo(button_bit(&k.name).is_some_and(|b| r.held(b)))
            }
            (Op::PhoneJoined, _) => Value::YesNo(r.joined),
            _ => Value::Number(0.0),
        })
    }
}

/// A move for one step: right and ahead (Terra Forge's ahead is -z), times
/// a speed in metres a second.
fn step_move(right: f32, ahead: f32, speed: f32) -> Value {
    let d = speed * STEP;
    Value::Position([right * d, 0.0, -ahead * d])
}

/// The values for each chain an event box starts this step: the phone's
/// number, then the event's own values.
pub(super) fn fires(k: &LogicNode, events: &[(usize, PhoneEvent)]) -> Vec<Vec<Value>> {
    let number = |seat: usize| Value::Number(seat as f32 + 1.0);
    let button = |i: usize| {
        BUTTONS
            .get(i)
            .is_some_and(|b| b.eq_ignore_ascii_case(k.name.trim()))
    };
    events
        .iter()
        .filter_map(|(seat, e)| match (k.op, e) {
            (Op::PhoneJoins, PhoneEvent::Joined)
            | (Op::PhoneLeaves, PhoneEvent::Left)
            | (Op::PhoneShaken, PhoneEvent::Shaken) => Some(vec![number(*seat)]),
            (Op::PhoneSwung, PhoneEvent::Swung { strength }) => {
                Some(vec![number(*seat), Value::Number(*strength)])
            }
            (Op::PhoneThrows, PhoneEvent::Threw(t)) => Some(vec![
                number(*seat),
                Value::Number(t.power),
                Value::Number(t.angle_degrees),
                Value::Number(t.aim_degrees),
            ]),
            (Op::PhoneButtonPressed, PhoneEvent::Pressed(i))
            | (Op::PhoneButtonReleased, PhoneEvent::Released(i))
                if button(*i) =>
            {
                Some(vec![number(*seat)])
            }
            _ => None,
        })
        .collect()
}
