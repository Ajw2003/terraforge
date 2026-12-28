//! Promises of Play mode's own controls: how you play (the top bar's
//! choice), and the strip above the view while playing.

use super::stage::{Owner, R, Stage, cube, want};
use super::{Keep, Promise};
use tf_play::{PlayerKind, SPEEDS};

pub fn promises() -> Vec<Promise> {
    let mut out = Vec::new();
    for k in PlayerKind::ALL {
        out.push(player(k));
    }
    out.push(strip(
        "Stop",
        "Stops playing. Your scene is as it was before. Key: F5 or Esc.",
        stop,
    ));
    out.push(strip(
        "Pause",
        "Everything waits while paused: physics, the player and the weather.",
        pause,
    ));
    out.push(strip("Go on", "Goes on playing after Pause.", pause));
    out.push(strip(
        "Step",
        "While paused, runs one sixtieth of a second.",
        step,
    ));
    for v in SPEEDS {
        out.push(speed(v));
    }
    out.push(strip(
        "Phones",
        "Play with phones' tilt and touch. Opens the Phones tab beside the Inspector.",
        phones,
    ));
    out
}

/// Phones on the strip opens the Phones tab, and a pretend phone added
/// there while playing joins the game.
fn phones() -> R {
    let mut r = super::stage::Rules::new();
    let joins = r.add(tf_logic::Op::PhoneJoins);
    r.keep((joins, 0), "joined", None);
    let s = super::things::with_phone(
        r,
        vec![super::logic::field("joined", tf_logic::PinKind::Number)],
    )?;
    want(
        s.h.app.layout_state.right_tab == crate::layout::RightTab::Phones,
        || "Phones should open the Phones tab beside the Inspector".into(),
    )?;
    want(
        s.game().variable(tf_logic::SCENE, 0, "joined") == Some(1.0),
        || "a pretend phone added from the Phones tab while playing should join the game".into(),
    )
}

fn strip(control: &'static str, says: &'static str, f: fn() -> R) -> Promise {
    Promise {
        place: "Play strip",
        control,
        on: "",
        says,
        keep: Keep::Check(Box::new(f)),
    }
}

fn player(k: PlayerKind) -> Promise {
    let (says, f): (&'static str, fn() -> R) = match k {
        PlayerKind::FreeCamera => ("Fly anywhere, through hills and walls.", free_camera),
        PlayerKind::FirstPerson => ("Walk on the ground at a person's height.", first_person),
        PlayerKind::ThirdPerson => (
            "Walk as the scene's character, with the camera behind it.",
            third_person,
        ),
    };
    Promise {
        place: "Top bar > How you play",
        control: k.word(),
        on: "",
        says,
        keep: Keep::Check(Box::new(f)),
    }
}

/// Pick how you play from the top bar's list.
pub fn play_as(s: &mut Stage, k: PlayerKind) -> R {
    let combo =
        s.h.seen()
            .iter()
            .find(|w| w.widget.label.starts_with("How you play"))
            .map(|w| w.widget.label.clone())
            .ok_or("the top bar has no How you play list")?;
    s.click(&combo)?;
    s.click(k.word())?;
    want(s.h.app.play.player.kind == k, || {
        format!(
            "picking {} left {}",
            k.word(),
            s.h.app.play.player.kind.word()
        )
    })
}

fn first_person() -> R {
    let mut s = Stage::new();
    s.start_player(20.0);
    play_as(&mut s, PlayerKind::FirstPerson)?;
    s.play()?;
    s.wait(3.0);
    let eye = s.eye();
    let ground = s.ground(eye.x, eye.z);
    want((eye.y - ground - 1.65).abs() < 0.3, || {
        format!(
            "walking, the eye should be about 1.65 m above the ground, but it is {:.2} m above it",
            eye.y - ground
        )
    })
}

fn third_person() -> R {
    let mut s = Stage::new();
    s.start_player(1.7);
    play_as(&mut s, PlayerKind::ThirdPerson)?;
    s.play()?;
    s.wait(1.0);
    let start = s
        .game()
        .world
        .feet()
        .ok_or("the third-person player has no feet")?;
    s.h.hold(&["W"], 120);
    let feet = s
        .game()
        .world
        .feet()
        .ok_or("the third-person player has no feet")?;
    let eye = s.eye();
    let walked = feet - start;
    want(
        walked.length() > 3.0 && (feet.y - s.ground(feet.x, feet.z)).abs() < 0.2,
        || {
            format!(
                "holding W for 2 s, the character should walk on the ground: it went {:.2} m and is {:.2} m above the ground",
                walked.length(),
                feet.y - s.ground(feet.x, feet.z)
            )
        },
    )?;
    // The camera is behind it: back the way it came, and above its feet.
    let back = (eye - feet) * tf_core::glam::Vec3::new(1.0, 0.0, 1.0);
    want(
        back.length() > 1.0 && back.dot(walked) < 0.0 && eye.y > feet.y + 0.5,
        || {
            format!(
                "the camera should be behind the character, but it is {:.2} m to the side or ahead of it and {:.2} m above its feet",
                back.length(),
                eye.y - feet.y
            )
        },
    )
}

fn free_camera() -> R {
    let mut s = Stage::new();
    s.start_player(3.0);
    play_as(&mut s, PlayerKind::FreeCamera)?;
    s.play()?;
    // Q flies down, through the ground.
    s.h.hold(&["Q"], 90);
    let eye = s.eye();
    let ground = s.ground(eye.x, eye.z);
    want(eye.y < ground - 5.0, || {
        format!(
            "the free camera should fly down through the ground, but it stopped {:.2} m above it",
            eye.y - ground
        )
    })
}

fn scene_bytes(s: &mut Stage) -> Vec<u8> {
    s.app().scene_file(None).unwrap().to_bytes()
}

fn stop() -> R {
    let mut s = Stage::new();
    s.start_player(1.7);
    let at = s.spot(8.0);
    let p = s.add(Owner::Model, cube(), at, 3.0);
    s.physics(&p, &["Pushed by physics"])?;
    let before = scene_bytes(&mut s);
    let camera = s.app().camera.position;
    s.play()?;
    s.h.hold(&["W"], 60);
    s.wait(1.0);
    s.click("Stop")?;
    want(!s.h.app.playing(), || "Stop didn't stop playing".into())?;
    want(scene_bytes(&mut s) == before, || {
        "after Stop the scene file isn't byte for byte as it was".into()
    })?;
    want(s.app().camera.position == camera, || {
        "after Stop the editor's view isn't back where it was".into()
    })
}

fn steps(s: &Stage) -> u64 {
    s.game().world.clock.steps
}

fn pause() -> R {
    let mut s = Stage::new();
    s.start_player(10.0);
    s.play()?;
    s.wait(0.5);
    s.click("Pause")?;
    let at = steps(&s);
    let eye = s.eye();
    s.wait(1.0);
    want(steps(&s) == at && s.eye() == eye, || {
        format!(
            "paused for a second, play ran {} steps and the player moved {:.2} m",
            steps(&s) - at,
            s.eye().distance(eye)
        )
    })?;
    s.click("Go on")?;
    s.wait(0.5);
    want(steps(&s) > at + 20, || {
        "Go on didn't start play again".into()
    })
}

fn step() -> R {
    let mut s = Stage::new();
    s.start_player(10.0);
    s.play()?;
    s.click("Pause")?;
    let at = steps(&s);
    s.click("Step")?;
    s.wait(0.5);
    want(steps(&s) == at + 1, || {
        format!("Step ran {} steps, not one", steps(&s) - at)
    })
}

fn speed(v: f32) -> Promise {
    // Every speed Play offers must be named here; one that isn't fails.
    let control = if v == 1.0 {
        "Normal"
    } else if v == 0.5 {
        "Half"
    } else if v == 0.25 {
        "Quarter"
    } else {
        ""
    };
    Promise {
        place: "Play strip > Speed",
        control,
        on: "",
        says: "Slows everything down, to see what happens.",
        keep: Keep::Check(Box::new(move || speed_check(control, v))),
    }
}

fn speed_check(control: &str, v: f32) -> R {
    want(!control.is_empty(), || {
        format!("Play offers a speed of {v} that no promise names: add it in promises/play.rs")
    })?;
    let mut s = Stage::new();
    s.start_player(10.0);
    s.play()?;
    s.click(control)?;
    let at = steps(&s);
    s.wait(2.0);
    let ran = (steps(&s) - at) as f32;
    let want_steps = 120.0 * v;
    want((ran - want_steps).abs() <= 3.0, || {
        format!("at {control} speed, 2 seconds ran {ran} steps, not {want_steps}")
    })
}
