# Design: custom joint markers (any creature)
Date: 2026-12-20. Mode: standard. Size: medium. Approved by the owner on 2026-12-20 ("Build it with your picks": 1A, 2A, 3A).

Built as designed, with these differences: no "Start again from" row in step 3 (go Back to Pick the body type instead); a branch hangs from the bone that ends at its dot (`Start::ParentEnd`) so turning one neck never turns another; joints move with the move handles from PR 110.

Pictures (in `custom-joint-markers/`):
1. [The screen with a custom layout](custom-joint-markers/1-custom-screen.png)
2. [Adding, branching, removing and re-joining](custom-joint-markers/2-add-branch-remove.png)
3. [Where a new joint goes in depth](custom-joint-markers/3-where-a-new-joint-goes.png)
4. [Joints to bones, skin and export](custom-joint-markers/4-joints-to-bones-and-export.png)
5. [Choice 1: where a custom layout starts](custom-joint-markers/5-choice-where-it-starts.png)

## 1 Intent
The owner asked for "a custom mode so you can place however many you want wherever you want for something like a monster". Their screenshot shows a three-headed, two-winged, two-legged monster with the Two legs layout drawn over it: the side necks get arm markers, the wings get nothing, and two heads have no bones at all.

Success: rig that monster in Characters mode. Start from Two legs, drag the arm dots out along the wings, click up each side neck to add its joints, press Make skeleton and skin, and every head, neck, wing and leg bends on its own. Export the .glb and Unity shows a bone for each, with the names you see in Terra Forge.

## 2 Goals, non-goals, anti-goals
Goals:
- Add a joint anywhere: as many as you want, each joined to one other joint.
- Branch: any joint can have any number of joints after it (three necks off one chest).
- Remove a joint without losing the ones after it.
- Re-join a joint to another one.
- Rename joints, and set their side (left, middle, right) so skinning and mirroring work.
- Mirror: adding or moving a joint on one side does the other side too.
- Works on top of every body type's layout, plus a new Empty start.
- Moving a joint uses the same move gizmo as the rest of the model. The other thread fixing joint marker moving is building that gizmo; this work uses it and doesn't add its own drag.
- Every change is one History line (Ctrl+Z), and the layout is saved with the scene.
- Skeleton, skin, posing, clips and the .glb export work with custom layouts.
- Docs, Keyboard shortcuts, the Guide step text, hover notes, Glossary, changelog.

Non-goals (this round):
- Ready-made walk or fly clips made for a creature's own shape. Custom layouts get a gentle Sway clip (section 5.6); walk and pose clips still work where the Two legs or Four legs bones were kept.
- Picking Unity Humanoid parts for new bones by hand (choice 2).
- Saving a custom layout as a reusable template for other models. Easy to add later; say if you want it.
- Painting skin weights by hand.

Anti-goals:
- Old characters that change. A layout made before this opens and rigs exactly as now.
- A click that adds a joint when you meant to move one. Adding only happens in its own tool.
- Deleting a joint that drops a whole limb.

## 3 What the code does now
- `tf_anim::rig::Markers` (`crates/tf_anim/src/rig.rs:83`) already holds any tree: a list of bones, each with a parent, a start dot (`heads`) and either its own end dot or the start of a child (`TipFrom`). Templates fill it in (`fit_two_legs` and the rest). So custom layouts need no new kind of data, only ways to add, remove and re-join.
- `build_skeleton` (`rig.rs:213`) turns any `Markers` into a `Skeleton`, and skinning (`weights.rs`) follows the nearest bones for any shape. Bones on one side don't pull the other side, using each bone's `Side`.
- Dots are dragged in `marker_input` (`apps/terraforge/src/characters/view.rs:410`) on a sheet facing the camera. The other thread is replacing this with the model move gizmo.
- `BodyType` (`rig.rs:16`) has 4 kinds. Starter clips (`library.rs`) are made per kind by bone name.
- Export (`tf_anim::export`) writes every bone as a node, with `extras.unityHumanBone` when the bone has a Unity name.
- Characters tools: key 2 Move joint markers, key 3 Pose bones (`help/keys.rs:419`). Key 4 is free in Characters mode.

## 4 Choices for you

**Choice 1: where a custom layout starts** ([picture 5](custom-joint-markers/5-choice-where-it-starts.png)).
- A. **Edit any layout, plus an Empty start (my pick).** Place Two legs (or any type), then add, remove and re-join joints. A new body choice, "Custom (start empty)", gives one joint in the middle of the model to grow from.
  Why: for your monster, Two legs already gives hips, legs, middle neck and head; its arms become the wings by dragging; you add just the two side necks. Bones you keep keep their Unity names, so the ready-made clips still move them. Empty is there for shapes nothing fits.
- B. **Custom always starts empty.** Simpler to explain, but you place all 27 dots by hand for the monster, and nothing keeps a Unity name.

**Choice 2: Unity names for new bones.**
- A. **Automatic (my pick).** Kept template bones keep their Unity Humanoid names; new bones get your names and none. Unity reads a custom creature as a Generic rig, which is what Unity expects for a monster anyway.
  Why: Humanoid only fits person shapes, and a dropdown on every joint is clutter most creatures won't use.
- B. **A "Unity part" list on each joint**, so you could map, say, the middle head to Head by hand.

**Choice 3: how you add a joint.**
- A. **Its own tool, Add joints, key 4 (my pick).** Click the model to add; click a dot to pick it; the gizmo still moves the picked dot.
  Why: in the Move tool a missed click near a dot would otherwise drop a new joint by surprise.
- B. **Shift+click in the Move tool.** One tool fewer, but hidden unless you know the key.

## 5 How it works (with picks A, A, A)

### 5.1 The screen ([picture 1](custom-joint-markers/1-custom-screen.png))
Tool shelf: Look 1, Move 2, Pose 3, **Add 4**. Step 3 in the Inspector ("Check the joint markers") gets a **Picked joint** box: Name, Joined to (a list of the other joints), Side (left of the middle, middle, right), and two buttons: Add a joint after it, and Remove this joint (Delete). Under it: Mirror left and right, Show names under the mouse, and Start again from (the body types and Empty). The count line says joints and bones.

### 5.2 Adding and branching ([picture 2](custom-joint-markers/2-add-branch-remove.png))
In Add joints: click a dot to pick it. Click the model to add a joint joined to the picked one; the new joint is then picked, so clicking up a neck makes a chain. Pick any earlier joint to start a branch from it. "Add a joint after it" in the Inspector adds one a short step past the picked joint, in the direction its bone points, for when clicking the model is awkward.

### 5.3 Where the new joint goes ([picture 3](custom-joint-markers/3-where-a-new-joint-goes.png))
The click sends a line into the model. The joint goes half way between where the line goes in and where it first comes out: the middle of that neck, leg or wing, where a real bone would be. A click that misses the model (a thin antler, the air past a wing) puts the joint on a sheet facing you at the picked joint's depth. Either way you can move it after with its gizmo from any side.

### 5.4 Removing and re-joining
Delete (or the button) removes the picked joint. Joints after it join to the one before it, so nothing falls off. The root joint can only be removed when it has one joint after it, which then becomes the root. Joined to changes a joint's parent; the list leaves out the joint itself and joints after it, so you can't make a loop.

### 5.5 Names, sides and mirror
A new joint is named after the joint it grows from: "Left neck 3" after "Left neck 2", and "Joint 7" when there's no pattern. Its side comes from where it is: more than 2% of the model's width from the middle is left or right, otherwise middle. With Mirror on, adding a joint off the middle adds its twin on the other side ("Right neck 3"), joined to the twin of the picked joint. Names can be changed in the Inspector; Terra Forge keeps names unique by adding a number.

### 5.6 Bones, skin, clips, export ([picture 4](custom-joint-markers/4-joints-to-bones-and-export.png))
Every line between two dots is a bone. In the existing data a dot is either the start of a bone or the end of a bone with nothing after it, so adding after an end dot turns it into the start of a new bone. Make skeleton and skin works as now. The layout remembers which body type it came from while every bone of that type is still there, so its walk and pose clips still apply; added bones stay still in those clips. Once a template bone is removed, it counts as Custom. Custom layouts get one starter clip, Sway: each branch from the root sways gently, more toward its ends, so heads, wings and tails all move. The .glb export writes every bone with its name; kept template bones also carry their Unity name.

### 5.7 Saving and older files
`BodyType` gains `Custom`, saved like the others. Older scenes have no Custom layouts, so they load unchanged.

## 6 Tests
- `tf_anim`: add, branch, remove (children re-join), remove an end dot, re-join (no loops allowed), mirror add, unique names, side from position, depth half way through a test tube mesh, miss falls back to the sheet, body type stays until a template bone goes, Sway clip moves every branch, skeleton and weights for a three-neck shape, .glb export names.
- App: Add tool click adds one joint and one History line, Ctrl+Z removes it, Delete keeps children, Inspector rename and Joined to.
- Run the app and rig a three-necked test creature from Two legs and from Empty; screenshots in the PR.

## 7 Order of work
1. Wait for the gizmo fix from the other thread; build on its branch or main once merged.
2. `tf_anim` edits and tests.
3. Add tool, Inspector box, keys, Guide text, docs.
4. Run, screenshots, PR for review (not merged).
