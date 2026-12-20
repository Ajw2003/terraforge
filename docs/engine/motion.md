# Phones: motion control through Drop Motion

What phones do for the person using them is in docs/MOTION.md. This page is how the code does it
and how to change it. Read [Rust for C# and Python people](RUST-FOR-CSHARP-AND-PYTHON.md) first if
Rust is new, and [Logic and C# scripts](logic.md) for how boxes run.

## Where it lives

| File | What's in it | In C# terms |
|---|---|---|
| `crates/tf_motion/src/feed.rs` | Drop Motion's `/game` messages (`FeedMessage`, `parse`), button names, a buzz message | the wire format |
| `crates/tf_motion/src/frame.rs` | The one basis change from the phone's axes (`quat_from_phone`), `facing`, `look_rotation` | Drop Motion's `PhoneAxes.cs` and `DropMotionPlayer.Facing` |
| `crates/tf_motion/src/gestures.rs` | `Gestures` and `Tuning`: tilt, pointer, turn, swing, shake | Drop Motion's `MotionGestures.cs` |
| `crates/tf_motion/src/throw.rs` | `ThrowDetector`: hold A, swing, let go | the stone sample's `ThrowDetector` |
| `crates/tf_motion/src/phones.rs` | `Phones`: the eight seats, centring, one `step` per fixed step, events, buzz, pretend phones | Drop Motion's `DropMotionPlayer` and `PhoneDevices` together |
| `crates/tf_motion/src/runtime.rs` | `DropMotionLink`: starts Drop Motion, reads its feed on its own thread, sends buzzes | Drop Motion's `DropMotion.cs` |
| `crates/tf_logic/src/run/phones.rs` | What the Phones boxes do while playing: reading the phones once a step, the events, values, Buzz and Recentre | |
| `crates/tf_logic/src/csharp/phones.rs` | Show as C# for the Phones boxes | |
| `scripting/TerraForge.Scripting/Phones.cs` | `Phone(1)...`, `BuzzPhone`, `WhenPhoneSwung` and the rest for C# scripts | |
| `apps/terraforge/src/phones_ui.rs` | The Phones section of the Inspector: Start phones, QR codes, live bars, pretend phones | |

## How a reading becomes a box's value

1. Drop Motion's runtime sends one JSON line per event on `ws://127.0.0.1:8780/game`. The feed's
   thread (`runtime.rs`, `read_feed`) parses it and calls `Phones::apply`, which keeps the newest
   turn, acceleration and spin for that seat, and the fastest spin and biggest jolt since the last
   step.
2. Once each fixed step, `Game::read_phones` (`run/phones.rs`) calls `Phones::step`. That works out
   every seat's gestures from the centred turn (`Seat::orientation`), and hands back each seat's
   `Reading` and the events since the last step (joined, a button, a swing, a shake, a throw).
3. Event boxes start their chains from those events (`fires`), and value boxes read that step's
   `Reading` (`Game::phone_value`). C# scripts get the same readings and events in their step line.

Reading once a step keeps the rule that the same input gives the same game, and the kept fastest
spin means a flick between two steps still counts.

```rust
// crates/tf_motion/src/phones.rs (shortened): the centred turn, in the player's own frame
fn orientation(&self) -> Quat {
    self.facing.inverse() * self.raw * self.centre.inverse() * self.facing
}
```

```csharp
// Drop Motion's DropMotionPlayer.Orientation, which this copies
Quaternion.Inverse(_facing) * RawOrientation * Quaternion.Inverse(_centre) * _facing
```

```python
# the same with numpy-quaternion
facing.inverse() * raw * centre.inverse() * facing
```

The gestures work in the **motion frame** (x right, y up, z ahead), Drop Motion's Unity frame, so
the same numbers come out in both and Drop Motion's Unity tests are this crate's tests. Terra
Forge's world has ahead as -z; only `ahead_to_world` and the Move outputs turn one into the other.

## To change...

| To change | Open | Change |
|---|---|---|
| how far a lean is a full tilt, the still zone, the pointer's size, swing and shake thresholds | `crates/tf_motion/src/gestures.rs` | `Tuning` |
| how hard a throw must be for full power, how far it can be aimed | `crates/tf_motion/src/throw.rs` | `FULL_POWER_DEGREES_PER_SECOND`, `MAX_AIM_DEGREES` |
| which phone buttons recentre, which hold a throw | `crates/tf_motion/src/feed.rs` | `RECENTRE_BUTTONS`, `THROW_BUTTONS` |
| the port or address of Drop Motion's feed | `crates/tf_motion/src/runtime.rs` | `PORT`, `GAME_URL` |
| how long Start phones waits for Drop Motion | `crates/tf_motion/src/runtime.rs` | `START_SECONDS` |
| what a pretend swing, shake or throw does | `crates/tf_motion/src/phones.rs` | `pretend_move` |
| what a Phones value box gives | `crates/tf_logic/src/run/phones.rs` | `phone_value` |
| which events start which boxes | `crates/tf_logic/src/run/phones.rs` | `fires` |
| a Phones box's title, help line or pins | `crates/tf_logic/src/vocab.rs` | its case in `Op::word` |

### Add a Phones box

The same five places as any box ([Logic and C# scripts](logic.md), "Add a new box"), with the
work in the Phones files: add it to `enum Op` and `Op::ALL` in `crates/tf_logic/src/vocab.rs` with
`G::Phones`, then what it does in `crates/tf_logic/src/run/phones.rs`, its C# in
`crates/tf_logic/src/csharp/phones.rs`, and the C# it calls in
`scripting/TerraForge.Scripting/Phones.cs`. If it needs something new from the phones, add it to
`Reading` in `crates/tf_motion/src/phones.rs`, and to `phones_json` in
`crates/tf_csharp/src/host.rs` for C#.

## Tests that cover it

`crates/tf_motion/tests/gestures.rs`: Drop Motion's Unity cases, the feed, centring, a swing
between steps, buttons, buzz and pretend phones. `crates/tf_logic/tests/phones.rs`: the boxes in
Play mode with pretend phones, and Show as C#. `crates/tf_csharp/tests/phones.rs`: a phone graph
and its C# move a thing the same (skipped without the .NET 10 SDK).

Source of truth: `crates/tf_motion`, `crates/tf_logic/src/run/phones.rs`,
`crates/tf_logic/src/csharp/phones.rs`, `scripting/TerraForge.Scripting/Phones.cs` and
`apps/terraforge/src/phones_ui.rs`. Change this page with them.
