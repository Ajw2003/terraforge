# Characters

Written 2026-12-17 by the rigging and character animation work (branch `m5-characters` of
Ajw2003/terraforge, pull request into main). Source of truth: `crates/tf_anim` (pure Rust, no window
or GPU) and `apps/terraforge/src/characters/` (the editor mode). Change this note with the code.
The file written for Unity is described in "The .glb file for Unity" below.

## Axes and units

Metres, Y up, the character faces +Z, its left side is +X (same as glTF, Blender export, Mixamo).
Right-handed, like the rest of TerraForge. A character's own origin is at its feet (base at y = 0).
In the scene the character has a place: position (where its origin goes), turn (degrees around
up) and size, set in Model mode and saved in character.json as `place`. A character with no saved
place (every file saved before this) stands on the terrain centre, as before. In Animate mode and
in the movie its position track wins over this place.

## The pieces (`tf_anim`)

| type | what it is |
|---|---|
| `Character` | `name`, `source`, `mesh: Mesh`, `skeleton: Option<Skeleton>`, `skin: Option<Skin>`, `body: Option<BodyType>`, `clips: Vec<Clip>`, `saved_poses`, `skeleton_from_file`. Serde: save it as is. |
| `Mesh` | positions, normals, colours (linear RGB), u32 indices |
| `Skeleton` / `Bone` | bones in parent-first order. `Bone { name, label, parent, rest: Transform, tip, side, deform, unity }`. `name` is the stable id (Unity Humanoid name when auto-rigged), `label` is the plain-words name for the UI, `unity` is the HumanBodyBones slot if any |
| `Skin` | per point: 4 bone indices + 4 weights, plus `inverse_bind` matrices |
| `Transform` | local translation, rotation (Quat), scale, relative to the parent bone |
| `Pose` | `local: Vec<Transform>`, one per bone, same order as the skeleton |
| `Clip` | `name`, `length` (s), `looping`, `tracks: Vec<Track>` |
| `Track` | `bone` (bone NAME, not index), keyed `translation`, `rotation`, `scale` (`Key { time, value }`), `interpolation: Linear | Step` |

Tracks address bones by name, so a clip can move between characters whose bones share names
(every auto-rigged person has the same 21 names). A track with an empty list leaves that part alone.

## Using it from the timeline

```rust
let skel = ch.skeleton.as_ref().unwrap();
let base = ch.rest_pose().unwrap();            // or the character's edited pose
let pose = clip.sample(skel, &base, t);        // one clip at time t (wraps if looping, holds if not)
clip_b.apply(skel, &mut pose, t2, 0.4);        // blend a second clip in at 40 %
let (positions, normals) = ch.deformed(Some(&pose)); // CPU-skinned mesh for drawing
let bones = pose.bone_segments(skel);          // (start, tip) per bone, model space
```
- `Pose::world(skel)` gives model-space matrices; `Pose::skin_matrices(skel, &skin.inverse_bind)` the
  matrices a GPU skinning shader would need (the editor skins on the CPU today).
- Keying: `Clip::from_poses(name, skel, &[(time, pose), ...], looping)` makes a clip from poses.
  A timeline track can keep a list of `(time, Pose)` and build a `Clip` from it, or edit `Track`s directly.
- IK for keying by hand: `ik::reach_two_bone`, `ik::reach_chain`, `ik::aim`, `ik::chain_to`.
- Ready-made poses and starter clips: `library::poses(body)`, `library::apply_pose`,
  `library::starter_clips(skel, body)`.

## Making a rig (what the Characters mode does)

1. `import::load(path)` or `import::from_gltf_bytes(bytes, name)` → `Imported` (character + notes).
   glTF/GLB: mesh, skeleton, skin and animations. FBX (binary): shape only, no skeleton or animations
   yet (auto-rig instead). OBJ: shape only. Textures are not read; vertex and material colours are.
2. `rig::fit_markers(&mesh, body, options)` guesses joint markers; `Markers::set(id, pos, mirror)` moves one.
3. `Character::rig(&markers, WeightOptions { softness })` builds the skeleton (`rig::build_skeleton`)
   and the skin (`weights::auto_weights`). `unrig()` takes it off.
4. Body types: `TwoLegs` (21 Humanoid bones), `FourLegs` (body, four legs, tail), `Chain` (snake,
   tail, plant), `OnePiece` (one bone).

## Export

`export::to_glb(&character, current_pose: Option<&Pose>) -> Vec<u8>`: binary glTF with mesh, skin,
skeleton and every clip (`extras.loop`, `extras.length`), plus a clip named `export::CURRENT_POSE_CLIP`
("Current pose") when the pose differs from rest. `import::from_gltf_bytes` reads it back the same.

## In the editor (`apps/terraforge`)

- State: `EditorApp.chars: CharacterState`; the part that undo restores is `CharacterDoc`
  (`character: Option<Arc<Character>>`, `markers`, `pose`, `step`, `skeleton_from_file`, `place`).
  Undo uses one shared history, `History<Snapshot>`. `Snapshot` is a struct with one optional
  field per part of the scene; characters use `Snapshot::characters(doc)`, which fills
  `characters: Option<Box<CharacterDoc>>`. Other modes add their own field the same way.
- `CharacterDoc.place: Option<CharacterPlace { position, turn, size }>` is the character's place
  in the scene. `character_placement()` is the matrix every mode draws and picks with; with no
  place it is the old move to the terrain centre (`character_offset()`).
- One character at a time for now. Several characters in a scene are later work.

### Posing with handles

In Characters mode's **Pose** tool, click a bone to pick it (this is not a History line). It is the
same bone pick as in Model mode, so an undo there keeps the two in step. A click on a handle
without dragging keeps the bone picked; a click on empty space picks no bone. Handles show on it ([GIZMOS.md](GIZMOS.md)): rings turn any bone; arrows and the centre dot also show on the
root (moves the whole skeleton) and on hands and feet (the arm or leg follows, using
`ik::reach_two_bone`). Pointing at a handle names it in the status bar. The handles follow the
bone's joint while you drag. **Space: World / Local** in the strip above the view sets which way
they point; Local uses the bone's own turn. Hold Ctrl to snap.

A drag that starts on a handle uses the handle. A drag that starts anywhere else works as before:
drag a bone line and a hand or foot reaches, any other bone points. Each drag is one History line,
and only the pose changes; the rig's rest pose never does. While a clip is showing, posing waits,
as before: "A clip is showing. Press Use this frame as the pose, or pick No clip, to pose by hand."

The same bones can be picked, turned and moved in Model mode (the character must be picked first;
there the pick is a History line and changes the same pose; while a clip is showing, a bone drag
there waits with the same message) and in Animate mode, where turning or moving a bone keys the
character's Pose track instead (docs/TIMELINE.md).

### Bringing a character in from Model mode

**File > Bring in a model...** in Model mode, or dropping a file there, makes a file with a skeleton
the character, without leaving Model mode. It takes the old character's place, keeps the timeline
tracks, and is one History step. Ctrl+Z on that step also puts back the body type picked here and
what was showing (the clip, its time and the import notes); `Snapshot.character_view` holds them
(`CharacterState::view`). **File > Open a model...** still works in every mode as before. See
docs/MODELING.md.

## Not done yet

- FBX skeletons and animations; textures.
- Several characters in one scene.
- Editing the points and faces of a rigged character in place.
- Root motion (walk clips walk in place).
- GPU skinning (CPU is fine for low to medium poly).

## The .glb file for Unity

Written 2026-12-17 by the rigging and character animation work (branch `m5-characters` of
Ajw2003/terraforge). Source of truth: `crates/tf_anim/src/export.rs` (`to_glb`) and its test
`crates/tf_anim/tests/export.rs`. Change this note with them. 

**File > Export character for Unity (.glb)** writes `exports/<name>.glb`: one binary glTF 2.0 file
per character. Not checked inside Unity yet; the test reads the file back with the Rust `gltf` crate
and checks every bone position of every clip.

### What is in the file

- Node 0 `<name>` (the character's root, no transform). Child `<name>_Model` holds mesh 0 and skin 0.
  The bone nodes are also children of node 0, roots first, parents before children.
- Mesh: `POSITION`, `NORMAL`, `COLOR_0` (linear RGB float, vertex colours), `JOINTS_0` (u16, 4 per
  point), `WEIGHTS_0` (4 per point, sum 1), u32 indices. One material `<name>_Colours`: white base,
  metallic 0, roughness 0.9, double sided. As with placed objects, the colour is in the vertices, so
  the Unity material must use vertex colour (TerraForge's ground and plant shading,
  albedo = vertex colour); a plain Lit material shows white.
- Units and axes: metres, +Y up, the character faces +Z, the base of the model at y = 0 (feet on the
  ground). TerraForge space, so the companion's mapping Unity = (-x, y, z) (the Unity companion package's choice) is exactly
  what glTFast and UnityGLTF already do on import. Nothing more to flip.
- Skeleton: one node per bone with its rest translation, rotation (quaternion x, y, z, w) and scale.
  Bone names are kept as they are. Auto-rigged bones use Unity's HumanBodyBones names, and each such
  bone node has `extras.unityHumanBone` = that name:
  - Two legs (21 bones): `Hips, Spine, Chest, Neck, Head`, and for Left and Right: `Shoulder,
    UpperArm, LowerArm, Hand, UpperLeg, LowerLeg, Foot, Toes` (for example `LeftUpperArm`).
  - Four legs: `Hips, Spine, Chest, Neck, Head`, front legs `LeftFrontUpperLeg ... LeftFrontFoot`,
    back legs `LeftBackUpperLeg ...`, and `Tail1, Tail2 ...`. Only the body bones carry
    `unityHumanBone`; Unity's Humanoid avatar is for two-legged bodies, so animals stay Generic.
  - Bendy chain: `Root, Segment1, Segment2 ...`. One piece: `Root`.
  - A skeleton that came in a file keeps its own names; `unityHumanBone` is set where the name
    matches a HumanBodyBones name, ignoring case, spaces, `_`, `.` and common prefixes such as
    `mixamorig:`.
- Skin 0: `inverseBindMatrices` and `joints` (the bone nodes), `skeleton` = the first root bone.
- Animations: one per clip, named as in the editor (built-in clips: `Breathe (standing still)`,
  `Walk in place`, `Wave hello`, `Look around` for people; animals get their own short list).
  Channels: translation, rotation, scale per bone, as keyed. Samplers `LINEAR` or `STEP`.
  `extras.loop` (bool) and `extras.length` (seconds) per animation. glTF has no loop flag, so the
  importer has to read `extras.loop` and set the clip's loop time itself.
- With a node material (**Use this material on > Character** in Materials mode): the points are
  cut apart where the sides of the box projection meet (`tf_anim::export::with_points_cut`, skin
  weights copied), `TEXCOORD_0` holds the box-projected texture positions made on the rest shape
  ((0, 0) at the picture's top-left, one repeat per metre), and the material is named after the node
  material, with `extras.terraforge_material` (its file name without `.tfmat`) and
  `extras.unity_shader`. The material's Unity shader and pictures go into `exports/materials/<name>/`
  (`exports/timeline_<shot>/materials/` for the Timeline export). Put that material on the model in
  Unity with **Box UV** off.
- `Current pose`: when the character's pose differs from its rest pose, one more animation with that
  name holds it (two identical keys, 1/30 s apart, no loop). That is how a posed character shows up
  posed in Unity.

### Reading it in Unity (for the Unity-side export task)

1. Import with glTFast (`com.unity.cloud.gltfast`) or UnityGLTF. Both give a Generic rig with an
   Animation or Animator and the clips.
2. Loop: for each clip, set loop from `extras.loop` (glTFast keeps extras only when asked; reading the
   JSON chunk of the .glb directly is a fine fallback: it is plain glTF JSON).
3. Humanoid (optional, two-legged only): build an Avatar at import time with
   `AvatarBuilder.BuildHumanAvatar`, with a `HumanDescription` whose `human` list maps each bone node
   name to its `extras.unityHumanBone`. The model is in a T-pose at rest when auto-rigged, which is
   what Unity wants. Then the clips can retarget to other Humanoid characters. Not tried yet.
4. Pose: to show the character as posed in TerraForge, sample the `Current pose` clip at time 0
   (`AnimationClip.SampleAnimation`) or play it on a non-looping state.
5. FBX instead of glTF: not written. If the export task needs FBX for Unity's own Humanoid import
   pipeline, it can convert this .glb (for example with Blender's command line, or the FBX SDK) or
   add an FBX writer later. The bone names already fit.

### Where the character stands in the scene

The .glb has no world position: the character's place in the scene (set in Model mode) is kept in
character.json, not in the .glb. When characters join the scene bundle, the
suggestion is an entry like
`"characters": [ { "id": 1, "file": "characters/person.glb", "position": [x, y, z], "yaw": 0.0,
"clip": "Walk in place", "time": 0.0 } ]` in TerraForge space. That is for the Unity companion task
(owner of `scene.json`) to accept or change.
