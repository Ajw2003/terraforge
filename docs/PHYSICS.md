# Physics

Physics is stage 1 of Play mode (docs/design/2026-12-19-play-mode-design.md). Each object kind in the
Library, and each model in Model mode, has physics settings: is it solid, is it a trigger zone, what
shape stands in for it, and how it moves. The settings are saved with the scene and go out with the
Godot, Unity and glTF exports. Play mode (docs/PLAY-MODE.md) runs it: things fall, roll and
get pushed, and you walk among them.

Source of truth: `crates/tf_physics` (settings, shapes, the world and the walker),
`apps/terraforge/src/physics_ui.rs` (the Inspector section and the outlines in the view) and
`apps/terraforge/src/physics_export.rs` (the export record). Change this note with them.

## Settings

Select an object or a model, then open **Physics** in the Inspector. Every copy of a Library object
shares its settings. A change is one step in History.

| Setting | What it does | Simple panel |
|---|---|---|
| **Solid** | Things bump into it. Off: you walk through it. | yes |
| **Trigger zone** | Not solid; game rules hear when something goes in or comes out. | yes |
| **Shape** | Automatic, Box, Ball, Capsule or Exact (see below). | yes |
| **Moves** | Stays still, Pushed by physics, or Moved by logic. | yes |
| **Layer** | Which of the game's layers it is on, as Unity's `gameObject.layer`, picked from the layers named under Layers in the Logic list. Layers can pass through each other, and rays can look at some only. The player and the ground are on Default. Exports don't carry the layer yet. | yes |
| **Weight** | In kilograms, for things pushed by physics. | Full only |
| **Bounce** | 0 is a dead stop, 1 bounces back as high. When two things meet, the bouncier one decides. | Full only |
| **Grip** | 0 is ice, 1 is rubber. When two things meet, the slipperier one decides. The ground lets each thing's own Bounce and Grip decide. | Full only |
| **Can skip on water** | For stage 2's water: a flat stone skips. | Full only |

Good guesses when nothing is set: trees have a solid trunk (a capsule), small plants are walked
through, and everything else is a solid box or wrapped shape that stays still.

## Shapes

- **Automatic** picks for you: a capsule for tall thin things, a box when the model nearly fills its
  box, and otherwise a wrapped shape (the model wrapped tightly, with no dents).
- **Box**, **Ball** and **Capsule** fit the model's box.
- **Exact** uses the model's own triangles. Only for things that stay still: anything that moves
  uses Automatic instead, because moving dented shapes are slow and unreliable.

**View > Physics shapes** draws every shape as an outline; trigger zones are dashed.

## The export record

`objects.json` (Unity, version 2) has `objects[].physics`, and the whole-scene glTF has
`extras.terraforge_physics` on each placed object's node. Both are left out for objects that are
neither solid nor a trigger zone. Shapes are in the model's own space, in TerraForge's axes, before
a copy's size.

```json
{ "solid": true, "trigger_zone": false, "moves": "stays_still",
  "weight_kg": 10.0, "bounce": 0.1, "grip": 0.6, "can_skip_on_water": false,
  "shape": { "kind": "capsule", "center": [0.0, 3.0, 0.0], "radius": 0.4, "height": 6.0 } }
```

- `moves`: `stays_still`, `pushed_by_physics` or `moved_by_logic`.
- `shape.kind`: `box` (`center`, `size`), `ball` (`center`, `radius`), `capsule` (`center`,
  `radius`, `height` counting both rounded ends), `hull` (a convex collider from the object's mesh)
  or `mesh` (the mesh's triangles; only for things that stay still).

## In each engine

| TerraForge | Godot 4 | Unity |
|---|---|---|
| Stays still | `StaticBody3D` | collider, no Rigidbody |
| Pushed by physics | `RigidBody3D` with `mass` and a `PhysicsMaterial` | collider and Rigidbody |
| Moved by logic | `AnimatableBody3D` | collider and kinematic Rigidbody |
| Trigger zone | `Area3D` | collider with Is Trigger |
| Box, Ball, Capsule | Box, Sphere, CapsuleShape3D | Box, Sphere, CapsuleCollider |
| Wrapped shape | `ConvexPolygonShape3D` | convex MeshCollider |
| Exact | `ConcavePolygonShape3D` | MeshCollider |
| Bounce, Grip | `bounce`, `friction` | bounciness, static and dynamic friction |

Godot: each solid copy is a body that holds the place and turn, with the model and its shape under
it holding the size, because Godot bodies should not be scaled.

Unity: in the TerraForge window's **Objects** page, **Physics from TerraForge > Check physics in an
objects export…** reads `objects.json` and lists which objects get which collider; **Use this
physics** adds them to the objects already in the scene, replacing the colliders and Rigidbody they
had. Objects spread later with the brush need the button again.

Unreal and USD exports have no physics yet.

## Checked so far

Unit tests cover the settings file, shapes, stepping, rays, trigger zone events, Bounce and Grip
against the ground and each other, the walker (slopes, sliding off slopes too steep to climb,
steps, jumping, touching things), the History step, the scene file, the outlines and each export's
text. The Unity part is compiled by the Unity check; nobody has opened the exports in Godot or Unity yet.
