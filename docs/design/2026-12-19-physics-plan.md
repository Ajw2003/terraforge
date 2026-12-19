# Physics (stage 1) implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Give everything in a Terra Forge scene a solid shape and real physics, with settings in plain words, saved with the scene and exported, ready for Play mode (stage 2).

**Architecture:** A new headless crate `crates/tf_physics` wraps Rapier 3D behind Terra Forge's own small API (settings, shapes, a world, events, a walker). The app adds a Physics section to the Inspector, a `physics` scene-file section and a Show shapes outline. Exports write the same settings as engine colliders.

**Tech Stack:** Rust 2024, `rapier3d` 0.36 (Apache-2.0, f32, 3D), `tf_core::glam` 0.30 (Rapier uses its own glam through `glamx`, so values cross as arrays), serde.

**Spec:** `docs/design/2026-12-19-play-mode-design.md` (sections 5 "Physics settings on each object", 10 steps 1 and 2, 11 tests).

## Global Constraints

- Only `apps/terraforge` knows about windows and UI; `tf_physics` has no GPU, window or egui code (docs/DESIGN.md section 4).
- Physics steps at a fixed 60 steps a second (`STEP = 1.0 / 60.0`).
- Settings words, exactly: Solid; Shape: Automatic, Box, Ball, Capsule, Exact; Moves: Stays still, Pushed by physics, Moved by logic; Weight (kg); Bounce (0 to 1); Grip (0 to 1); Trigger zone; Can skip on water.
- Exact is only allowed when Moves is Stays still; otherwise it falls back to Automatic.
- Defaults: Solid yes, Automatic, Stays still, weight 10 kg, bounce 0.1, grip 0.6. Plants: Solid only for pine and leafy trees (a trunk capsule).
- Saved types are `Serialize + Deserialize` with `#[serde(default)]`; old scene files open with defaults (docs/PROJECT-FILES.md "Adding a feature to scene files").
- Hover notes through `.note(...)`; new words in the Glossary; `cargo fmt --check`, `cargo clippy --workspace`, `cargo test --workspace` pass; a CHANGELOG.md line per change.

## File structure

```
crates/tf_physics/
  Cargo.toml
  src/lib.rs        re-exports, STEP, ThingId, Pose (position + rotation)
  src/settings.rs   Settings, Shape, Moves, defaults, plant defaults
  src/shape.rs      Resolved shapes, guessing Automatic from points, errors
  src/world.rs      World: ground heightfield, things, step, poses, ray, events
  src/walker.rs     Walker: Rapier character controller with gravity and jump
  tests/            behaviour tests (fall, roll, rest, triggers, walker)
apps/terraforge/src/physics_ui.rs   Inspector Physics section, Show shapes toggle
apps/terraforge/src/project/sections.rs   new "physics" section
crates/tf_engines/src/godot.rs     bodies and collision shapes per object
unity/com.terraforge.companion/... colliders and Rigidbodies from objects.json
docs/PHYSICS.md, Glossary, CHANGELOG.md
```

### Task 1: Settings and shapes

**Files:** Create `crates/tf_physics/{Cargo.toml,src/lib.rs,src/settings.rs,src/shape.rs}`; modify root `Cargo.toml` (`tf_physics` and `rapier3d` in `[workspace.dependencies]`).

**Interfaces — produces:**
- `pub struct Settings { solid: bool, shape: Shape, moves: Moves, weight_kg: f32, bounce: f32, grip: f32, trigger_zone: bool, can_skip_on_water: bool }` with `Default` and `Settings::for_plant(is_tree: bool)`.
- `pub enum Shape { Automatic, Box, Ball, Capsule, Exact }`, `pub enum Moves { StaysStill, PushedByPhysics, MovedByLogic }`, each with `word()` giving the plain word.
- `pub enum Resolved { Box { center: Vec3, half: Vec3 }, Ball { center: Vec3, radius: f32 }, Capsule { center: Vec3, half_height: f32, radius: f32 }, Hull(Vec<Vec3>), Mesh { points: Vec<Vec3>, triangles: Vec<[u32; 3]> } }`
- `pub fn resolve(settings: &Settings, points: &[Vec3], indices: &[u32]) -> Result<Resolved, ShapeError>`; `ShapeError::Empty` for no points, `ShapeError::Flat` when a hull can't be made.

Automatic picks: a capsule when the height is at least 2.5 times both widths; a box when the points fill at least 70% of their box (volume of the convex hull over box volume); otherwise a convex hull.

- [ ] Write failing tests: defaults; Exact with Pushed by physics resolves as Automatic; a cube's points resolve to Box with half (0.5, 0.5, 0.5); a tall thin cylinder resolves to Capsule; an empty mesh gives `ShapeError::Empty`; settings round-trip through JSON and `{}` loads as defaults.
- [ ] Run `cargo test -p tf_physics` and see them fail.
- [ ] Implement.
- [ ] Run the tests and see them pass. Commit "tf_physics: settings and shapes".

### Task 2: World, ground and stepping

**Files:** Create `crates/tf_physics/src/world.rs`, `crates/tf_physics/tests/world.rs`.

**Interfaces — consumes:** Task 1. **Produces:**
- `pub struct World`, `World::new()`, `World::set_ground(heights: &[f32], width: usize, depth: usize, spacing: f32)` (heights indexed `z * width + x`, as `tf_terrain::Heightmap`).
- `World::add(id: ThingId, settings: &Settings, shape: &Resolved, pose: Pose, scale: f32) -> Result<(), AddError>`; `World::remove(id)`.
- `World::step()` (one fixed step), `World::pose(id) -> Option<Pose>`, `World::set_target(id, pose)` for Moved by logic, `World::push(id, impulse: Vec3)`.

Ground: Rapier heightfields are indexed row = z, column = x, stored column first (`i + j * nrows`), centred on their own origin, with `scale` the whole size. So the ground collider is built from the transposed heights with scale `(size_x, 1, size_z)` and placed at `(size_x / 2, 0, size_z / 2)`.

- [ ] Failing tests: a ball dropped 5 m over flat ground lands at its radius height (within 2 cm) after 3 seconds; a ball on a 20 degree slope rolls downhill (its x grows); a box on flat ground comes to rest (speed under 1 cm/s after 3 s); a Stays still box never moves; ground heights at the four corners match `Heightmap::sample` through a downward ray (needs Task 3's ray, so this one lands in Task 3).
- [ ] Implement; pass; commit "tf_physics: world, ground and stepping".

### Task 3: Rays and events

**Files:** modify `world.rs`; create `crates/tf_physics/tests/events.rs`.

**Produces:** `World::ray(origin: Vec3, dir: Vec3, max: f32) -> Option<Hit { thing: Option<ThingId>, point: Vec3, normal: Vec3, distance: f32 }>` (`thing` is `None` for the ground); `World::events() -> Vec<Event>` drained each step; `enum Event { Entered { zone: ThingId, other: ThingId }, Left { zone, other }, Touched { a: ThingId, b: ThingId } }`.

- [ ] Failing tests: entering and leaving a trigger zone gives exactly one Entered and one Left; a falling box touching another gives one Touched; the ground-height ray test from Task 2; two runs of 600 steps with the same setup give identical poses.
- [ ] Implement with Rapier's collision events (`ActiveEvents::COLLISION_EVENTS`, sensors for trigger zones); pass; commit "tf_physics: rays and events".

### Task 4: Walker

**Files:** create `crates/tf_physics/src/walker.rs`, `crates/tf_physics/tests/walker.rs`.

**Produces:** `pub struct WalkerSettings { radius: f32 (0.35), height: f32 (1.8), max_climb_degrees: f32 (45), step_height: f32 (0.3), speed: f32 (4.0), jump_height: f32 (1.2), gravity: f32 (9.81) }`; `Walker::new(world: &mut World, at: Vec3, settings)`; `Walker::step(&mut self, world: &mut World, wish: Vec2, jump: bool)` where `wish` is the wanted direction on the ground (length up to 1); `Walker::position()`, `Walker::on_ground()`.

Uses Rapier's `KinematicCharacterController` with autostep and snap to ground; gravity is added by the walker each step (Rapier does not add it).

- [ ] Failing tests: walks up a 30 degree ramp; stops at a 60 degree ramp; steps up a 0.3 m ledge and not a 0.5 m one; a jump rises about the jump height (within 10%); stays on the ground walking downhill (no hopping).
- [ ] Implement; pass; commit "tf_physics: walker".

### Task 5: Settings in the scene and the Inspector

**Files:** create `apps/terraforge/src/physics_ui.rs`; modify `apps/terraforge/src/app.rs` (a `physics: PhysicsState` field), `apps/terraforge/src/modeling/panels.rs` (`object_rows` calls the Physics section), `apps/terraforge/src/project/sections.rs` (a `physics` section saving `physics/objects.json`), `apps/terraforge/src/project/tests.rs`, `apps/terraforge/src/help/glossary.rs`.

**Produces:** `PhysicsState { by_object: BTreeMap<String, tf_physics::Settings>, models: BTreeMap<u64, tf_physics::Settings>, plants_solid_trees: bool, show_shapes: bool }`, keyed by Library object name (every copy of an object shares its settings) and by Model-mode model id.

- [ ] Failing test in `project/tests.rs`: change a physics setting in `change_everything`, check it in `check_everything`; `every_part_of_a_scene_comes_back` passes.
- [ ] Inspector: a labelled Physics section, one open at a time like the others. Simple panels show Solid, Shape, Moves and Trigger zone; Full panels add Weight, Bounce, Grip and Can skip on water. Each change is one History step. Hover notes in plain words.
- [ ] Glossary: collider, trigger zone, fixed step.
- [ ] Pass; commit "Physics section in the Inspector, saved with the scene".

### Task 6: Show shapes

**Files:** modify `apps/terraforge/src/physics_ui.rs` and the viewport overlay that draws gizmo lines (`apps/terraforge/src/gizmo.rs` has the line drawing helpers).

- [ ] A Show shapes toggle in the Physics section and View menu draws each solid object's resolved shape as a thin outline (boxes as boxes, balls and capsules as rings, hulls and meshes as their edges, ground not drawn). Trigger zones use a dashed outline. No motion.
- [ ] Test the outline building headless (a box gives 12 edges; a capsule gives 3 rings and 4 lines).
- [ ] Commit "Show shapes".

### Task 7: Exports

**Files:** modify `crates/tf_engines/src/godot.rs` (+ its tests), the Unity objects export (`apps/terraforge/src/export_objects.rs`, docs/export-objects.md) and `unity/com.terraforge.companion` (the objects importer), and `crates/tf_export` (glTF node extras).

- [ ] Godot: solid objects become `StaticBody3D` (Stays still), `RigidBody3D` (Pushed by physics, with `mass` and a `PhysicsMaterial` for bounce and friction) or `AnimatableBody3D` (Moved by logic), each with a `CollisionShape3D` (BoxShape3D, SphereShape3D, CapsuleShape3D, ConvexPolygonShape3D or ConcavePolygonShape3D); trigger zones become `Area3D`. Test the written text.
- [ ] Unity: `objects.json` gains a `physics` block per object (version bump, older readers ignore it); the companion adds BoxCollider, SphereCollider, CapsuleCollider or MeshCollider (convex for hulls), a Rigidbody for Pushed by physics (kinematic for Moved by logic), `isTrigger` for zones, and a PhysicMaterial for bounce and grip. Unity CI compiles it.
- [ ] glTF: the settings as `extras.terraforge_physics` on each node.
- [ ] docs/PHYSICS.md, docs/ENGINE-EXPORTS.md, docs/export-objects.md, CHANGELOG.md. Commit "Physics in the Godot, Unity and glTF exports".

## Self-review

Spec coverage (play mode design): physics settings and defaults (Tasks 1, 5), shapes and Exact rule (1), ground heightfield (2), fixed step (2), trigger zones and touches (3), rays (3), walker for the First-person player (4), Show shapes (6), scene file section (5), exports (7), tests from section 11 that need no Play mode (2, 3, 4). Water floating and skipping, Play mode itself, Live values and lessons are stage 2, as the design's build steps 3 to 6 say.
