# Models, characters and the timeline

This page covers polygon modeling (`tf_model`), characters with skeletons and animation
(`tf_anim`), and the cinematic timeline (`tf_timeline`). None of them draws anything: Model mode,
Characters mode and Animate mode in the app drive them (see [The interface](interface.md)). What
they do for the person using them is in docs/MODELING.md, docs/CHARACTERS.md and docs/TIMELINE.md.

## Polygon modeling: tf_model

Every tool works on plain data: a `Mesh` is lists of points and faces, and undoing a step means
keeping a copy of the mesh from before it. Units are metres, Y is up, as everywhere in TerraForge.

```rust
// crates/tf_model/src/mesh.rs (shortened)
pub struct Mesh {
    pub positions: Vec<Vec3>,
    pub faces: Vec<Face>,
    /// Edges where the UV map may be cut open.
    pub seams: BTreeSet<Edge>,
    pub materials: Vec<MaterialSlot>,
    // ...
}

pub struct Face {
    pub verts: Vec<u32>,     // indexes into `positions`, going round the face
    pub uvs: Vec<Vec2>,      // one per corner, in the same order
    pub material: u16,       // index into `Mesh::materials`
    // ...
}
```

```csharp
public class Mesh
{
    public List<Vector3> Positions = new();
    public List<Face> Faces = new();
    public SortedSet<Edge> Seams = new();
    public List<MaterialSlot> Materials = new();
}

public class Face
{
    public List<uint> Verts = new();
    public List<Vector2> Uvs = new();
    public ushort Material;
}
```

```python
@dataclass
class Face:
    verts: list[int]
    uvs: list[Vec2]
    material: int

@dataclass
class Mesh:
    positions: list[Vec3]
    faces: list[Face]
    seams: set[Edge]
    materials: list[MaterialSlot]
```

A face can have any number of corners (as in Blender), and is cut into triangles only for drawing
and export.

| File | What's in it |
|---|---|
| `crates/tf_model/src/mesh.rs` | `Mesh`, `Face`, `Edge`, `MaterialSlot`, triangulating |
| `crates/tf_model/src/model.rs` | `Model` (a mesh with a name, place and modifiers), `ModelList` |
| `crates/tf_model/src/primitives.rs` | `Primitive`: cube, grid, circle, cone, spheres, torus |
| `crates/tf_model/src/ops.rs` | the edit tools: `extrude`, `inset`, `bevel` and more |
| `crates/tf_model/src/select.rs` | `MeshSelection`, edge loops and rings |
| `crates/tf_model/src/modifiers.rs` | `Modifier` (mirror, array, bevel, subdivision, solidify, boolean, decimate), `FACE_LIMIT`, `BOOLEAN_FACE_LIMIT` |
| `crates/tf_model/src/csg.rs`, `crates/tf_model/src/subdiv.rs`, `crates/tf_model/src/decimate.rs` | boolean cuts, smoothing, fewer faces |
| `crates/tf_model/src/uv.rs` | `unwrap`, `smart_project`, `pack`: UV maps |
| `crates/tf_model/src/check.rs` | `check_mesh`: holes, flipped faces and other problems |
| `crates/tf_model/src/clipboard.rs` | copying and pasting geometry and models |
| `crates/tf_model/src/import.rs`, `crates/tf_model/src/export.rs`, `crates/tf_model/src/fbx.rs` | models in, and out as glTF and FBX |

| To change | Open | Change |
|---|---|---|
| a starting shape | `crates/tf_model/src/primitives.rs` | its function, such as `cube` or `torus` |
| what an edit tool does | `crates/tf_model/src/ops.rs` | its function, such as `extrude` or `bevel` |
| when modifiers stop for being too big | `crates/tf_model/src/modifiers.rs` | `FACE_LIMIT` and `BOOLEAN_FACE_LIMIT` |
| the keys in Model mode | `apps/terraforge/src/modeling/keys.rs` | |

To add an edit tool: write it as a function in `crates/tf_model/src/ops.rs` that takes the `Mesh`
and the selection and changes them, test it there on a `cube`, then give it a button and key in
`apps/terraforge/src/modeling/`.

## Characters: tf_anim

The path for a model without a skeleton: load it, pick a body type, place the joint markers,
build the skeleton, let TerraForge work out how strongly each bone moves each point (skin
weights), then pose it and play clips.

| File | What's in it |
|---|---|
| `crates/tf_anim/src/character.rs` | `Character`: the mesh, skeleton, clips and poses together |
| `crates/tf_anim/src/import/` | loading glTF, FBX and OBJ (`import::load`) |
| `crates/tf_anim/src/rig.rs` | `BodyType`, `Markers`, `fit_markers`, `build_skeleton` |
| `crates/tf_anim/src/skeleton.rs` | `Skeleton`, `Bone`, `Side` |
| `crates/tf_anim/src/weights.rs` | `auto_weights`: which bones move which points |
| `crates/tf_anim/src/pose.rs`, `crates/tf_anim/src/posing.rs` | `Pose`, pins, mirroring, copying poses |
| `crates/tf_anim/src/ik.rs`, `crates/tf_anim/src/controls.rs` | reaching for a point (IK), the arm and leg controls |
| `crates/tf_anim/src/clip.rs`, `crates/tf_anim/src/keys.rs` | `Clip`, `Track`, `Key`, `Layer`: animation clips and their keys |
| `crates/tf_anim/src/library.rs` | `poses`, `starter_clips`: the ready-made poses and clips |
| `crates/tf_anim/src/motion.rs` | walking across the ground (root motion) and closing loops |
| `crates/tf_anim/src/locomotion.rs` | animating a character the player walks around in Play mode: Idle, Walk, Run, Jump and Fall picked by how the player moves, and faded into each other |
| `crates/tf_anim/src/retarget.rs` | moving a clip from one skeleton to another |
| `crates/tf_anim/src/names.rs` | `HUMAN_BONES`: the standard bone names engines expect |
| `crates/tf_anim/src/bake.rs`, `crates/tf_anim/src/export.rs` | `EXPORT_FPS`, `to_glb`: characters out as .glb |

| To change | Open | Change |
|---|---|---|
| the body types and their skeleton templates | `crates/tf_anim/src/rig.rs` | `BodyType` |
| the ready-made poses and starter clips, and the clips made for walking in Play mode | `crates/tf_anim/src/library.rs` | `poses`, `starter_clips` and `moving_clips` |
| frames a second in exported animation | `crates/tf_anim/src/bake.rs` | `EXPORT_FPS` |
| how skin weights are worked out | `crates/tf_anim/src/weights.rs` | `auto_weights` |

Tests are in `crates/tf_anim/tests/`: rigging, animating, the IK controls, glTF import and export.

## The timeline: tf_timeline

A `Sequence` holds tracks: camera and place tracks hold keys, each saying how the value travels to
the next with an `Ease`; character tracks hold clip strips; a scene track keys the sun and weather;
sound tracks place sounds; camera cuts say which camera is looking. `Sequence::sample` says what
everything is at one moment, and that is all the interface, the movie export and the glTF export
need.

| File | What's in it |
|---|---|
| `crates/tf_timeline/src/sequence.rs` | `Sequence`, `Track`, `TrackKind`, `Strip`, `Cut`, `Sample` |
| `crates/tf_timeline/src/channel.rs` | `Channel`, `Key`, `CameraPose`, `Place`, `Settings`: keyed values |
| `crates/tf_timeline/src/ease.rs` | `Ease`: Steady, Smooth, Smooth start, Smooth stop, Hold |
| `crates/tf_timeline/src/pose.rs` | `PoseKey`: keying a character's bones |
| `crates/tf_timeline/src/sound.rs` | `SoundStrip` |
| `crates/tf_timeline/src/unity.rs` | the timeline for Unity's Timeline |

| To change | Open | Change |
|---|---|---|
| how a key travels to the next | `crates/tf_timeline/src/ease.rs` | `Ease` |
| what one moment of the timeline gives | `crates/tf_timeline/src/sequence.rs` | `Sequence::sample` |

Tests: `crates/tf_timeline/tests/timeline.rs`.

Source of truth: `crates/tf_model`, `crates/tf_anim` and `crates/tf_timeline`. Change this page
with them.
