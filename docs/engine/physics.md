# Physics: solid things, trigger zones, rays and the walker

What physics does for the person using it is in docs/PHYSICS.md. This page is how the code does it
and how to change it. Read [Rust for C# and Python people](RUST-FOR-CSHARP-AND-PYTHON.md) first
if Rust is new.

TerraForge doesn't write its own physics solver. It uses **Rapier** (https://rapier.rs), a
physics engine written in Rust, the way a Unity game uses PhysX. `tf_physics` wraps Rapier in
TerraForge's own small set of words (Solid, Stays still, Pushed by physics, Trigger zone), so the
rest of TerraForge never talks to Rapier directly. If you want to change how a thing behaves, the
change is almost always in `tf_physics`, not in Rapier.

## Where it lives

| File | What's in it | In C# or Unity terms |
|---|---|---|
| `crates/tf_physics/src/lib.rs` | `STEP` (1/60 s) and the list of what the crate offers | |
| `crates/tf_physics/src/settings.rs` | `Settings` (solid, shape, moves, weight, bounce, grip, trigger zone), `Shape`, `Moves`: the words in the Inspector | a Rigidbody and Collider's settings |
| `crates/tf_physics/src/shape.rs` | `resolve`: a model's points become a box, ball, capsule, wrapped hull or exact mesh; `Resolved` | choosing a Box, Sphere, Capsule or Mesh Collider |
| `crates/tf_physics/src/world.rs` | `World`: the ground, adding things, stepping, poses, pushes, rays, events; `ThingId`, `Pose`, `Hit`, `Event` | `Physics` and the scene's physics |
| `crates/tf_physics/src/walker.rs` | `Walker` and `WalkerSettings`: the first-person body | a `CharacterController` |
| `crates/tf_physics/src/outline.rs` | lines that draw a shape for the editor's Show shapes | Gizmos for colliders |
| `apps/terraforge/src/physics_ui.rs` | the Physics section of the Inspector | the Inspector for a Rigidbody |
| `apps/terraforge/src/physics_export.rs` | the physics written into Unity and glTF exports | |
| `crates/tf_physics/tests/world.rs`, `crates/tf_physics/tests/walker.rs`, `crates/tf_physics/tests/settings_file.rs` | tests | the test project |

## How a thing becomes physics

1. The person picks settings in the Inspector (`apps/terraforge/src/physics_ui.rs`). They are
   kept per Library object, so every copy of a rock shares them.
2. When Play starts, `EditorApp::play_scene` in `apps/terraforge/src/play.rs` lists every thing
   that is solid, a trigger zone, or has game rules, with its `Settings` and its shape from
   `resolve` (`crates/tf_physics/src/shape.rs`).
3. `PlayWorld::new` in `crates/tf_play/src/world.rs` calls `World::add` for each. `add` picks the
   Rapier body from the settings:

```rust
// crates/tf_physics/src/world.rs
let body = match (settings.trigger_zone, settings.moves) {
    (true, _) | (false, Moves::StaysStill) => RigidBodyBuilder::fixed(),
    (false, Moves::PushedByPhysics) => RigidBodyBuilder::dynamic().ccd_enabled(true),
    (false, Moves::MovedByLogic) => RigidBodyBuilder::kinematic_position_based(),
}
```

```csharp
// The same choice in Unity terms
if (settings.TriggerZone || settings.Moves == Moves.StaysStill) { /* static collider, no Rigidbody */ }
else if (settings.Moves == Moves.PushedByPhysics) { rb.isKinematic = false; rb.collisionDetectionMode = CollisionDetectionMode.Continuous; }
else /* MovedByLogic */ { rb.isKinematic = true; }
```

```python
if settings.trigger_zone or settings.moves == Moves.STAYS_STILL:
    body = FixedBody()
elif settings.moves == Moves.PUSHED_BY_PHYSICS:
    body = DynamicBody(continuous=True)
else:
    body = KinematicBody()
```

   Weight becomes Rapier's density (weight divided by the shape's volume), grip becomes friction
   and bounce becomes restitution, both kept between 0 and 1. When two things meet, the
   slipperier grip and the bouncier bounce win (`friction_combine_rule(CoefficientCombineRule::Min)`
   and `restitution_combine_rule(CoefficientCombineRule::Max)`), so Grip 0 is ice on anything and
   Bounce 1 bounces off anything. Rapier's own rule averages the two, which made Bounce 1 on the
   ground come back a quarter as high and Grip 0 grip. The ground has full grip and no bounce, so
   each thing's own settings decide how it meets the ground. A trigger zone becomes a sensor:
   things pass through it, and it reports who came in and went out.
4. Every step, `World::step` moves everything on by 1/60 s and turns Rapier's collision messages
   into TerraForge's `Event`s: `Entered`, `Left` (trigger zones) and `Touched` (two solid things
   started touching; `None` is the ground). Touches with a walker are left out here, because the
   walker reports its own (below).

Ids: each thing in physics has the same id as the placed object it stands for (`ThingId`), and
Rapier keeps that id (plus one, so 0 can mean the ground) in each body's `user_data`. That is how
an event from Rapier is turned back into "the boulder touched the ground".

## The walker

The walking body is a capsule moved by Rapier's character controller, plus TerraForge's own rules
for falling and stepping up ledges. The player controller in `tf_play` decides how fast it goes
and when it jumps (see [Play mode](play.md#the-players-step)); the walker does the moving, in
`Walker::step_moving` in `crates/tf_physics/src/walker.rs`:

```rust
// crates/tf_physics/src/walker.rs (shortened)
/// The speed upwards that rises `jump_height` against gravity.
pub fn jump_speed(&self) -> f32 {
    (2.0 * self.settings.gravity * self.settings.jump_height.max(0.0)).sqrt()
}

pub fn step_moving(&mut self, world: &mut World, velocity: Vec2, jump: Option<f32>) {
    let s = self.settings;
    let dt = crate::STEP;
    if let Some(up) = jump {
        self.fall_speed = -up;                                 // leave the ground going up
        self.on_ground = false;
    }
    self.fall_speed += s.gravity * dt;                         // gravity, every step
    let desired = Vec3::new(velocity.x, -self.fall_speed, velocity.y) * dt;
    // Rapier moves the capsule as far along `desired` as it can, sliding along walls
    // and slopes it can climb, and says whether it ended up on the ground.
    let (mut center, mut grounded) = try_move(self.center, desired);
    // Blocked while walking: try up by step_height, across, and down again (a ledge).
    // ...
    self.center = center;
    self.on_ground = grounded;
    if self.on_ground && self.fall_speed > 0.0 {
        self.fall_speed = 0.0;                                 // landed
    }
}
```

```csharp
public float JumpSpeed() => MathF.Sqrt(2f * Settings.Gravity * MathF.Max(Settings.JumpHeight, 0f));

public void StepMoving(World world, Vector2 velocity, float? jump)
{
    var s = Settings;
    float dt = Physics.Step;
    if (jump is float up) { fallSpeed = -up; onGround = false; }
    fallSpeed += s.Gravity * dt;
    var desired = new Vector3(velocity.X, -fallSpeed, velocity.Y) * dt;
    var (center, grounded) = TryMove(this.center, desired);
    // ... step up ledges ...
    this.center = center;
    onGround = grounded;
    if (onGround && fallSpeed > 0f) fallSpeed = 0f;
}
```

```python
def jump_speed(self) -> float:
    return math.sqrt(2 * self.settings.gravity * max(self.settings.jump_height, 0))

def step_moving(self, world, velocity: Vec2, jump: float | None):
    s = self.settings
    if jump is not None:
        self.fall_speed, self.on_ground = -jump, False
    self.fall_speed += s.gravity * STEP
    desired = Vec3(velocity.x, -self.fall_speed, velocity.y) * STEP
    center, grounded = self.try_move(self.center, desired)
    # ... step up ledges ...
    self.center, self.on_ground = center, grounded
    if self.on_ground and self.fall_speed > 0:
        self.fall_speed = 0
```

`fall_speed` counts downwards, so a jump sets it below zero. The jump speed comes from the
height: rising `h` metres against gravity `g` needs a speed of the square root of `2gh`.
`Walker::step` is a simpler way in, used by tests: a direction and a jump key.

Two more things happen in `step_moving`: it keeps what the capsule bumped into, so the player can
push things that are Pushed by physics, and a walker standing still on ground it can climb stays
exactly where it is (`STANDING_JITTER`), instead of creeping down the slope a little each step.

Three more rules sit on top of Rapier's character controller, which on its own got them wrong:

- **Too steep to stand on.** The controller counts a slope steeper than `max_climb_degrees` as
  ground, so the walker stood on a 60 degree hill, stopped falling every step and could jump its
  way up. `Walker::too_steep_below` looks at the ground under the body after each move; steeper
  than the limit (plus `SLIDE_MARGIN_DEGREES`) and the walker is `sliding`: not on the ground, so
  it can't jump, and it keeps falling, which the controller turns into sliding down the slope as
  on ice. A ray straight down tells a real slope from the corner of a ledge the walker stands at.
- **A start inside the ground.** Feet on a slope put the downhill side of the body into the
  ground, and the controller can't move a body that starts inside something. `Walker::clear_start`
  raises the start until the body is clear.
- **Touches.** The controller keeps 2 cm from everything, so Rapier never saw the walker touch a
  thing that stays still, and saw it touch the ground over and over. `Walker::touch` reports a
  `Touched` event when a thing comes within `TOUCH_REACH` of the body, and again only after it has
  gone further than `TOUCH_LETGO`. The ground isn't reported.

## To change...

| To change | Open | Change |
|---|---|---|
| gravity on things that fall and roll | `crates/tf_physics/src/world.rs` | `inner.gravity` in `World::new` |
| gravity on the walking player | `crates/tf_physics/src/walker.rs` | `gravity` in `impl Default for WalkerSettings` (the player and things have separate gravity) |
| jump height, walking speed, body size, steepest slope, ledge height | `crates/tf_physics/src/walker.rs` | `impl Default for WalkerSettings` |
| how the walker falls or steps up | `crates/tf_physics/src/walker.rs` | `Walker::step_moving` |
| how fast a jump leaves the ground | `crates/tf_physics/src/walker.rs` | `Walker::jump_speed` |
| when a jump is allowed, and how walking speeds up | `crates/tf_play/src/player.rs` | `Player::step` (see [Play mode](play.md)) |
| how two things' Bounce and Grip mix | `crates/tf_physics/src/world.rs` | `friction_combine_rule` and `restitution_combine_rule` in `World::add` |
| grip and bounce of the ground | `crates/tf_physics/src/world.rs` | `.friction(1.0)` and `.restitution(0.0)` in `World::set_ground` |
| how steep is too steep to stand on | `crates/tf_physics/src/walker.rs` | `max_climb_degrees` in `impl Default for WalkerSettings`, and `SLIDE_MARGIN_DEGREES` |
| how near the player must come to touch a thing | `crates/tf_physics/src/walker.rs` | `TOUCH_REACH` and `TOUCH_LETGO` |
| the Inspector's starting values for a new object | `crates/tf_physics/src/settings.rs` | `impl Default for Settings` |
| which plants are solid | `crates/tf_physics/src/settings.rs` | `Settings::for_plant` |
| when Automatic picks a box or a capsule | `crates/tf_physics/src/shape.rs` | `BOX_FILL` and `CAPSULE_TALL`, and the `Shape::Automatic` case of `resolve` |
| what a push does | `crates/tf_physics/src/world.rs` | `World::push` (an impulse in kg m/s) |
| how the Inspector shows physics | `apps/terraforge/src/physics_ui.rs` | |

### Add a new physics setting (for example, "floats in water")

1. Add a field to `Settings` in `crates/tf_physics/src/settings.rs`, with its starting value in
   `impl Default for Settings`. Older scene files keep opening because of `#[serde(default)]`.
2. Use it in `World::add` (or wherever it acts) in `crates/tf_physics/src/world.rs`.
3. Show it in the Inspector in `apps/terraforge/src/physics_ui.rs`, next to the other settings.
4. If engines should get it, add it to `apps/terraforge/src/physics_export.rs` and the format in
   docs/PHYSICS.md.
5. Test it in `crates/tf_physics/tests/world.rs`, and update the round trip in
   `crates/tf_physics/tests/settings_file.rs`. The compiler points at the test that builds a
   `Settings` with every field listed, because it is now missing one.

## Tests that cover it

`crates/tf_physics/tests/world.rs`: a dropped ball lands; a ball rolls downhill; a box comes to
rest and a still box never moves; rays find the ground at the right heights; a trigger zone reports
one enter and one leave; a falling box touches the ground once; the same setup gives the same
result twice; walk-through things aren't added. `crates/tf_physics/tests/bounce_and_grip.rs`:
Bounce 1 comes back about as high as it fell (a ball and a box), Bounce 0 lands dead and 0.5 is in
between, a bouncy ball bounces off a dead box, Grip 0 slides down a gentle slope and keeps sliding
across flat ground, Grip 1 sticks, ice slides on a grippy block. `crates/tf_physics/tests/walker.rs`:
walks up a gentle ramp, stops at a steep one, steps up a low ledge but not a high one, a jump rises
about the jump height, stays on the ground walking downhill, stands still on a slope it could
climb, slides off ground and a ramp too steep to climb and can't walk or jump up them, walking into
a thing touches it once (and again after backing off), standing beside it doesn't, and a ball
rolling into the walker touches it once. The settings themselves are tested at the
bottom of `crates/tf_physics/src/settings.rs`.

Source of truth: `crates/tf_physics`, `apps/terraforge/src/physics_ui.rs` and
`apps/terraforge/src/physics_export.rs`. Change this page with them.
