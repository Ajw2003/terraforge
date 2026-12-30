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
| `Clip` | `name`, `length` (s), `looping`, `tracks: Vec<Track>`, `layers: Vec<Layer>` (on top, bottom first) |
| `Track` | `bone` (bone NAME, not index), keyed `translation`, `rotation`, `scale` (`Key { time, value, shape }`), `interpolation` (the shape for keys with `shape: None`) |
| `Interpolation` | `Smooth` (Catmull-Rom), `Linear` (shown as "Steady (straight)"), `Ease` (slow in and out), `Step` ("Hold, then jump"). Per key or per track |
| `Layer` | `name`, `blend: LayerBlend` (`Add` = additive, `Replace`), `weight` 0 to 1, `bones` (empty = all), `muted`, `tracks` |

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
   yet (auto-rig instead). OBJ: shape only. Each point takes its colour from the material's colour picture where there is one, else from
   vertex and material colours.
2. `rig::fit_markers(&mesh, body, options)` guesses joint markers; `Markers::set(id, pos, mirror)` moves one.
3. `Character::rig(&markers, WeightOptions { softness })` builds the skeleton (`rig::build_skeleton`)
   and the skin (`weights::auto_weights`). `unrig()` takes it off.
4. Body types: `TwoLegs` (21 Humanoid bones), `FourLegs` (body, four legs, tail), `Chain` (snake,
   tail, plant), `OnePiece` (one bone), `Custom` (one bone up the middle to grow from).

## Ready-to-walk person

Bring in a model starts with **Ready-to-walk person** (`load_ready_person`): the practice person with
markers fitted for Two legs and the skeleton, skin and starter clips made from them
(`characters::ready_person`, the same person Play stands in with when a scene has no character). It
opens at the Try a pose step with its markers kept, so they can still be moved. It is for a first game,
where a player that walks matters and rigging can wait; "Choose your player" uses it.

## Custom joint layouts (`joint_edit`)

Any layout can be changed by hand, for creatures no body type fits (three heads, wings, six
legs). Design: docs/design/2026-12-20-custom-joint-markers-design.md.

- A dot is the start of a bone, or the end of a bone with nothing after it (`Markers::handles`).
- `Markers::add_after(dot, pos, model_width, mirror)` adds a joint. After an end dot, the end becomes
  the start of a new bone (a chain). After any other dot, the new bone is a branch that starts at
  that dot: `TemplateBone::start` is `ParentEnd` (hangs from the bone that ends there, so turning
  one neck never turns another) or `ParentStart` (a dot nothing ends at, like the first joint).
  A branch's start is not a dot of its own; `sync_starts` keeps it on its parent's dot.
- With mirror, a joint further than 2% of the model's width from the middle gets a twin
  (`Left ...` and `Right ...`), and a middle joint stays on the middle line.
- `remove(dot, mirror)`: the joints after it join to the one before it; branches at a removed dot
  move to the dot before. The first joint goes only when one chain follows it; an end with
  branches at its bone's start stays (`EditError`).
- `rejoin(bone, to)` (no loops; keeps where the bone starts), `rename` (unique, number added),
  `set_side`, `join_choices`, `joined_from` (the thin line to what a free joint hangs from).
- Names: carrying a chain on counts up (`Left neck 2` → `Left neck 3`); a new branch starts at
  `Joint 1` / `Left joint 1`.
- `TemplateBone::added` marks joints the user added. Adding keeps the body type, so Two legs and
  Four legs clips and poses still move the bones they name; removing, renaming or re-joining a
  body type's own bone makes the layout `Custom`. Kept bones keep their `unity` names, added ones
  have none, so Unity reads a custom creature as a Generic rig.
- `inside_point(mesh, origin, dir)`: half way between where a line goes into the mesh and where it
  first comes out, so a clicked joint lands inside the neck or wing.
- `library::starter_clips(skel, Custom)` gives one clip, Sway: every bone turns a few degrees, bones
  further from the first moving later.
- Older files have no `added` or `start` and load as before (`#[serde(default)]`).

In the editor: the Add joints tool (key 4) in Characters mode: click a dot to pick it, click the
model to add a joint after it (`characters/joints.rs`). Delete or Backspace removes the picked joint
in Move joint markers and Add joints. Step 3's Inspector has a Picked joint box: Name, Joined to,
Side, Add a joint after it, Remove this joint. Each change is one History line; when the skeleton is
already made, it is made again to fit (`Character::refit`), as when a dot is moved.

![Two side necks added to the practice person with Add joints](custom-joint-markers.png)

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

### Moving joint markers with handles

With **Move joint markers**, click a dot to pick it: the same move handles as Model mode show on
it ([GIZMOS.md](GIZMOS.md)): arrows keep to X, Y or Z, the squares to a flat plane, and the centre
dot moves freely. Dragging a dot itself moves it freely from where it was grabbed. Ctrl snaps to
0.1 m, Shift is fine control, X, Y or Z during a drag keep to that axis and Esc or a right click
puts it back. **Space: World / Local** (or X) turns the handles with the character. Mirror left
and right still moves the matching dot.

The tool works in every step that has markers: on the ghost markers before Place these markers
(only the preview changes), on the ghost skeleton before Make this skeleton (it follows the
dots), and after the skeleton is made, when letting go makes the skeleton and skin again to fit
(`Character::refit`, one History line). Refit keeps the clips; a starter clip that was never
changed is made again for the new bones. A skeleton that came in the model file has no markers.

![The knee marker's up arrow being dragged on the preview markers](joint-marker-handles.png)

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
and only the pose changes; the rig's rest pose never does. While a clip is being edited (the Play
and edit clips step), a handle drag keys the clip at the play head, on a whole frame, exactly like a
bone-line drag: both go through `set_shown_pose`, so pins hold and the History line reads "Keyed the
... at ... s".

The same bones can be picked, turned and moved in Model mode (the character must be picked first;
there the pick is a History line and changes the same pose; while a clip is being edited, a bone
drag or the bone's angle sliders key that clip at the play head instead) and in Animate mode, where turning or moving a bone keys the
character's Pose track instead (docs/TIMELINE.md).

### Rig controls (IK and FK, like the Blender plugin)

A person rig (Unity Humanoid bones) gets the controls from the Blender usability plugin while the
Pose tool is picked. Each of the five chains, **Left arm, Right arm, Left leg, Right leg and Back**,
poses by its control (IK, the default) or one bone at a time (FK). The Inspector's **Arms, legs and
back** rows switch them, both in the Try a pose step and while editing a clip. A switch keeps the
pose exactly; it is one History line, and it is saved with the project.

- **Square** at each IK hand and foot, and at the top of the back (the neck): drag it and the arm, leg or back
  bends to reach it. The hand or foot keeps its turn, as the plugin's copy-rotation does.
- **Diamond** with a dashed line from the elbow or knee: drag it to set which way the joint bends.
  Elbows fold backward, knees and the back forward; a straight limb gets a 0.01 rad pre-bend so it
  never flips.
- **Ground ring** under the hips, sized to the body: drag it to slide the whole character along the
  ground (root translation, height kept).
- **Circles** on every joint that turns one bone at a time, sized to the body's thickness there
  (`controls::joint_ring_sizes`). The bending bones of an IK chain are drawn thin and are not picked;
  only the current mode's controls show.
- **Feet stay planted**: moving the hips, the spine or anything above an IK leg (by a bone line or the
  W/E/R handles) keeps IK feet where they were; FK feet go along.

A hand or foot in an IK chain still reaches when its bone line is dragged; in FK it only turns, and
its move arrows are hidden. Squares, diamonds and the ring take the pick first, then the handles,
then bone lines and circles. Shapes, not colour alone, tell them apart.

Library: `tf_anim::controls` (`Chain`, `ChainMode`, `ChainModes::ik_chain_of`, `ik_control`,
`solve`, `hold_feet`, `ground_ring`, `move_ring`, `joint_ring_sizes`). App side:
`characters/rig_controls.rs` and the picking and drawing in `characters/view.rs`.

### Bringing a character in from Model mode

**File > Bring in a model...** in Model mode, or dropping a file there, makes a file with a skeleton
the character, without leaving Model mode. It takes the old character's place, keeps the timeline
tracks, and is one History step. Ctrl+Z on that step also puts back the body type picked here and
what was showing (the clip, its time and the import notes); `Snapshot.character_view` holds them
(`CharacterState::view`). **File > Open a model...** still works in every mode as before. See
docs/MODELING.md.

## Animation editing

Written 2026-12-17 by the animation editing work (branch `animation-editing`). Source of truth:
`crates/tf_anim/src/{keys,posing,motion,retarget,bake}.rs` with tests in
`crates/tf_anim/tests/animating.rs`, and the editor in `apps/terraforge/src/characters/clip_edit.rs`
(panel), `clip_sheet.rs` (dope sheet and curves) and `view.rs` (ghosts, pins, overlays).

In the Play step, once a clip is picked for editing:

- **Keys (dope sheet):** one row per bone with keys, a row for the whole clip on top. Click, Shift-click,
  box select; drag keys to move them in time (snapped to frames); copy and paste, mirrored paste.
  Key shapes as presets: Smooth, Steady (straight), Ease in and out, Hold then jump. Smooth keys
  (a strength slider, preview first).
- **Curves:** the same keys as lines per channel (move x/y/z, turn around x/y/z, size); drag a key's
  value up and down. Colour is never the only sign: each line is named.
- **Posing:** drag a bone in the view to turn it (keyed at the play head while a clip is edited);
  IK when dragging a hand or foot; pins (foot lock) keep a hand or foot still while the body moves;
  mirror pose, mirror the whole clip, left side onto right. `posing::lock_in_clip` (a foot locked in
  every frame of a clip) is in the library and tested, with no button yet.
- **Ghosts (onion skin):** 1 to 5 poses each side, default 2, before red and after green, fading out,
  hidden while playing.
- **Layers** (Detail: Full): add, mute, strength, Add on top (additive) or Replace, bones it touches,
  merge into the clip with a preview.
- **Loop and travel:** how far the end is from the start, "Close the loop" (blend), "Start the loop
  at" the play head, Trim; root motion: "Make it stay in place" (takes the travel out) or "Add travel" at a speed, both as previews with Keep and
  Cancel. `motion::RootMotion::of` says which a clip is.
- **Copy a clip from another character (retarget):** pick a character file (.glb/.gltf) or one of this
  character's clips; bones match by name, Humanoid slot or Mixamo name (`retarget::auto_map`), rest
  differences are taken out and travel scales with hip height. Unmatched bones are listed.
- Every change is one undo step, with a plain-words label. Reduce motion turns off fades and slides.

Keyboard keys follow Eden's Blender plugin (Industry Compatible base with Unity and Animate keys);
the panel lists them under "Keyboard keys (your Blender keys)":

| key | does |
|---|---|
| F6 or S | key the picked bones (all bones when none is picked) at the play head |
| Shift+W / E / R | key only the position / turn / size |
| Alt+S | delete the keys at the play head |
| F5 / Shift+F5 | add a frame after the play head / take the frame out (later keys move) |
| Ctrl+C, Ctrl+V, Ctrl+Shift+V | copy and paste the picked keys, or the pose when no keys are picked; Shift pastes mirrored |
| Alt+W / E / R | put the position / turn / size back to rest |
| Up / Down | pick the parent / first child bone |
| Ctrl+A, Ctrl+Shift+A | pick all keys, pick none |
| K, [, ] | pick the keys at, before, after the play head |
| Delete | delete the picked keys |
| Ctrl+D | copy the picked keys to one frame after the last picked key |
| , . or Left Right | one frame back or on; Ctrl+Left/Right (or Home, End) to the start or end |
| Space | play and stop |

Library calls the editor uses: `keys::key_pose`, `key_part`, `keys_at`, `next_key_time`,
`insert_time`, `remove_time`, `move_keys`, `copy_keys`/`paste_keys`, `set_shape`, `smooth_keys`,
`curve_keys`/`set_curve_value`; `posing::Pin`, `hold_pins`, `lock_in_clip`, `mirror_clip`,
`clear_part`, `copy_pose`/`paste_pose`; `motion::remove_travel`, `add_travel`, `loop_gap`,
`close_loop`, `shift_start`, `trim`; `retarget::auto_map`, `retarget_clip`; `bake::merge_layers`.

## Not done yet

- FBX skeletons and animations; textures.
- Several characters in one scene.
- Editing the points and faces of a rigged character in place.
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
  Channels: translation, rotation, scale per bone, as keyed. Samplers `LINEAR` or `STEP`: Smooth and
  Ease keys are written as straight lines at 30 keys a second (`bake::EXPORT_FPS`), and layers are
  merged into the clip first, so Unity plays what the editor shows.
  `extras.loop` (bool), `extras.length` (seconds) and `extras.rootMotion` (`"in_place"` or
  `"travels"`; turn on Apply Root Motion in the Animator for `travels`) per animation. glTF has no loop flag, so the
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
