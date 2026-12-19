# Play mode: the clock, the player and the running game

What Play mode does for the person using it is in docs/PLAY-MODE.md. This page is how the code
does it and how to change it. Read [Rust for C# and Python people](RUST-FOR-CSHARP-AND-PYTHON.md)
first if Rust is new.

## Where it lives

| File | What's in it | In C# terms |
|---|---|---|
| `crates/tf_play/src/lib.rs` | `PlayScene` (everything play starts from), `SceneThing`, `Ground`, and the list of what the crate offers | the project's public types |
| `crates/tf_play/src/clock.rs` | `Clock`: turns frames of any length into fixed steps, pause, speed | a fixed-timestep loop like Unity's `FixedUpdate` timer |
| `crates/tf_play/src/player.rs` | `PlayerKind` (free camera, first-person, third-person), `Actions` (what the player is asked to do), `PlayerSettings`, `View`, and `Player`: speeding up and slowing down, forgiving jumps, turning and the third-person camera | the player controller |
| `crates/tf_play/src/world.rs` | `PlayWorld`: physics, the player and every thing in play; `Problem` messages; `FALL_LIMIT` | the game world / scene runner |
| `apps/terraforge/src/play.rs` | the Play button and keys, reading the keyboard and mouse into `Actions`, the strip above the view, drawing the running game | the MonoBehaviour that drives it all and the UI |
| `crates/tf_play/tests/play.rs`, `crates/tf_play/tests/controller.rs` | tests: rolling, walking, jumping, flying, the same game every time, problems, pause and step; and how walking and jumping feel, and the third-person camera | the test project |

`tf_play` never touches the screen, so a test can play a whole game in a fraction of a second. The
game rules on top (Logic graphs and C# scripts) run in `tf_logic`, which wraps a `PlayWorld` in a
`Game`; see [Logic and C# scripts](logic.md).

## One frame, start to finish

Every frame the screen draws (about 60 to 144 a second), `EditorApp::play_frame` in
`apps/terraforge/src/play.rs`:

1. Reads the mouse into a turn and the keys into `Actions` (W A S D, Space, Shift, E and Q), and
   every key going down or up into a list for the game rules.
2. Calls `Game::frame(dt, &actions, &keys)` in `crates/tf_logic/src/run.rs`, which:
   1. turns the view at once (`PlayWorld::look`), so looking never waits for a step;
   2. asks the `Clock` how many fixed steps this frame owes (`Clock::advance`): time builds up,
      and every 1/60 of a second of it is one step, at most 5 a frame;
   3. for each step: `PlayWorld::begin_step`, then the game rules, then `PlayWorld::end_step`,
      which moves the player (`Player::step`), steps physics (`World::step`), reads back where
      every moving thing went, stops anything that fell out of the world, and keeps the events
      (touches, zones entered and left) for the rules' next step.
3. Shows any problems and script mistakes in the strip above the view.
4. Puts the editor camera at `PlayWorld::view()`, and hands `PlayWorld::moving()` (every moving
   thing's pose) to the drawing code. Both are smoothed between the last two steps with
   `Clock::between()`, so movement looks smooth on any screen.

Fixed steps are why the same keys always give the same game, at any frame rate.

## The main pieces, side by side

### Actions: what the player is asked to do

```rust
// crates/tf_play/src/player.rs
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Actions {
    /// x is right, y is forward, each -1 to 1.
    pub moving: Vec2,
    /// Up and down, for the free camera, -1 to 1.
    pub rise: f32,
    /// Turn, in radians, this frame: x turns right, y looks down.
    pub look: Vec2,
    /// Held down: a jump starts when it is first pressed, and letting go
    /// early makes the jump lower.
    pub jump: bool,
    pub run: bool,
    /// Third-person camera nearer (more than 0) or further (less than 0),
    /// in mouse-wheel notches, this frame.
    pub zoom: f32,
}
```

```csharp
public struct Actions
{
    public Vector2 Moving;   // x right, y forward, -1 to 1
    public float Rise;       // free camera up and down
    public Vector2 Look;     // radians this frame
    public bool Jump;        // held down; let go early for a lower jump
    public bool Run;
    public float Zoom;       // third-person camera, wheel notches this frame
}
```

```python
@dataclass
class Actions:
    moving: Vec2 = Vec2(0, 0)
    rise: float = 0.0
    look: Vec2 = Vec2(0, 0)
    jump: bool = False
    run: bool = False
    zoom: float = 0.0
```

Actions are named by what they do, never by key, so a gamepad or a phone can drive the same
player later. Keys become actions in `play_frame`:

```rust
// apps/terraforge/src/play.rs
let key = |k| if i.key_down(k) { 1.0 } else { 0.0 };
actions.moving = Vec2::new(key(Key::D) - key(Key::A), key(Key::W) - key(Key::S));
actions.rise = key(Key::E) - key(Key::Q);
actions.jump = i.key_down(Key::Space);
actions.run = i.modifiers.shift;
```

### The player's step

```rust
// crates/tf_play/src/player.rs, the walking part (shortened)
Body::Walking(w) => {
    // Speed up towards the wanted speed, and slow down to a stop.
    let along = right * moving.x + forward * moving.y;
    let run = if a.run { s.run_times } else { 1.0 };
    let wanted = Vec2::new(along.x, along.z) * s.walker.speed * run;
    let accel = s.acceleration * if grounded { 1.0 } else { s.air_control };
    let change = wanted - w.velocity;
    let most = accel * STEP;
    w.velocity += if change.length() <= most { change } else { change.normalize() * most };

    // Jumps: pressed now or a moment ago (the jump buffer); on the ground,
    // or a moment after leaving it ("coyote time").
    if a.jump && !w.jump_held {
        w.jump_wanted = s.jump_buffer_seconds;
    } else {
        w.jump_wanted -= STEP;
    }
    let can_jump = !w.jumped && w.since_ground <= s.coyote_seconds;
    let jump = (w.jump_wanted > 0.0 && can_jump).then(|| w.walker.jump_speed());
    // ... letting go early halves the rising speed ...

    w.walker.step_moving(world, w.velocity, jump);
    // ... face where it walks (third-person), keep the camera out of walls ...
}
```

```csharp
case WalkingBody w:
{
    var along = right * moving.X + forward * moving.Y;
    float run = a.Run ? s.RunTimes : 1f;
    var wanted = new Vector2(along.X, along.Z) * s.Walker.Speed * run;
    float accel = s.Acceleration * (grounded ? 1f : s.AirControl);
    var change = wanted - w.Velocity;
    float most = accel * Step;
    w.Velocity += change.Length() <= most ? change : Vector2.Normalize(change) * most;

    if (a.Jump && !w.JumpHeld) w.JumpWanted = s.JumpBufferSeconds;
    else w.JumpWanted -= Step;
    bool canJump = !w.Jumped && w.SinceGround <= s.CoyoteSeconds;
    float? jump = w.JumpWanted > 0f && canJump ? w.Walker.JumpSpeed() : null;

    w.Walker.StepMoving(world, w.Velocity, jump);
    break;
}
```

```python
# the walking part of Player.step
along = right * moving.x + forward * moving.y
run = s.run_times if a.run else 1.0
wanted = Vec2(along.x, along.z) * s.walker.speed * run
accel = s.acceleration * (1.0 if grounded else s.air_control)
change = wanted - w.velocity
most = accel * STEP
w.velocity += change if change.length() <= most else change.normalized() * most

if a.jump and not w.jump_held:
    w.jump_wanted = s.jump_buffer_seconds
else:
    w.jump_wanted -= STEP
can_jump = not w.jumped and w.since_ground <= s.coyote_seconds
jump = w.walker.jump_speed() if w.jump_wanted > 0 and can_jump else None

w.walker.step_moving(world, w.velocity, jump)
```

`Body` is an enum with data (section 4 of the Rust page): the player is either a free camera with
just an eye position, or a walking body (first- or third-person). The player decides how fast to
go and when to jump; the walker in `tf_physics` does the moving itself (slopes, ledges, falling);
see [Physics](physics.md#the-walker).

## To change...

| To change | Open | Change |
|---|---|---|
| walking speed, jump height, gravity on the player, body size, steepest slope, ledge height | `crates/tf_physics/src/walker.rs` | `impl Default for WalkerSettings` |
| how much faster running is, how quickly walking speeds up (`acceleration`), steering in the air (`air_control`), how forgiving jumps are (`coyote_seconds`, `jump_buffer_seconds`), turning speed, eye height, free camera speed, third-person camera distance and height | `crates/tf_play/src/player.rs` | `impl Default for PlayerSettings` |
| how near and far the third-person camera can go | `crates/tf_play/src/player.rs` | `CAMERA_NEAREST`, `CAMERA_FURTHEST` |
| how walking, jumping and the third-person camera work | `crates/tf_play/src/player.rs` | `Player::step` |
| how far down things may fall before they're stopped | `crates/tf_play/src/world.rs` | `FALL_LIMIT` |
| the speeds in the strip (Normal, Half, Quarter) | `crates/tf_play/src/clock.rs` | `SPEEDS` (and their names in `apps/terraforge/src/play.rs`) |
| how many steps a slow frame may catch up | `crates/tf_play/src/clock.rs` | `MAX_STEPS_A_FRAME` |
| steps a second | `crates/tf_physics/src/lib.rs` | `STEP`, and `StepSeconds` in `scripting/TerraForge.Scripting/Host.cs` to match; many tests step `1.0 / 60.0` at a time, and docs/PLAY-MODE.md and docs/CSHARP.md say 60 |
| which key does what | `apps/terraforge/src/play.rs` | `play_frame`, and the keys table in docs/PLAY-MODE.md and `apps/terraforge/src/help/keys.rs` |
| mouse look speed | `apps/terraforge/src/play.rs` | `LOOK_RADIANS_PER_POINT` (people also have a Look speed setting) |
| what a problem message says | `crates/tf_play/src/world.rs` | `Problem::message` |

### Add a new player action (for example, crouch)

1. Add a field to `Actions` in `crates/tf_play/src/player.rs`: `pub crouch: bool,`.
2. Set it from a key in `play_frame` in `apps/terraforge/src/play.rs`:
   `actions.crouch = i.key_down(Key::C);`.
3. Use it in `Player::step`, for example by lowering `w.walker.settings.height` and the eye while it's on.
4. Add a test to `crates/tf_play/tests/play.rs` that crouches and checks the eye is lower, and add
   the key to docs/PLAY-MODE.md's table.

Because `Actions` derives `Default`, every other place that makes one (`..Default::default()`)
keeps working without changes.

### Add a new kind of problem

Add a case to `enum Problem` in `crates/tf_play/src/world.rs`. The compiler then stops at every
`match` that needs to know about it (`Problem::message`, `Problem::thing`), which is the whole
list of places to change. Push it onto `self.pending` where it happens, and it shows in the strip.

## Tests that cover it

`crates/tf_play/tests/play.rs`: a ball rolls downhill and a box comes to rest; the walker walks
where it looks and jumps; the free camera flies through everything; the same input gives the same
game; a thing with no shape is left out; a thing that falls out is stopped once; a start off the
ground moves to the middle; pause and step; game rules can move and push things.
`crates/tf_play/tests/controller.rs`: walking speeds up and slows down smoothly; a jump just after
walking off a ledge still works; a jump pressed just before landing happens on landing; letting go
of jump early makes a lower jump; third-person starts at the character, sized to it, turns to face
where it walks, and its camera never goes into a wall. The app's own
Play tests are at the bottom of `apps/terraforge/src/play.rs` (stopping leaves the scene byte for
byte as it was).

Source of truth: `crates/tf_play` and `apps/terraforge/src/play.rs`. Change this page with them.
