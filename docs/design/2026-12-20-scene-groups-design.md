# Design: groups in the In the scene list
Date: 2026-12-20. Mode: standard. Size: medium. Approved by the owner on 2026-12-20, with choice 1 decided as "click in 3d view selects just one, shift click selects the group".

Pictures: [the list, now and with groups](2026-12-20-scene-groups-list.png) and [why a group is a folder, not a parent](2026-12-20-scene-groups-folder-or-parent.png).

## 1 Intent
The owner asked for "a way to organize the scene hierarchy and group together objects". Today Model mode's **In the scene** list is flat: 14 balls make 14 rows under Models, and there is no way to fold them away, name a set, or pick a set again later without Shift-clicking every row.

Success: pick the 14 balls, press Ctrl+G, name the group "Balls". The list shows one folded row. Click it, and the handles move, turn and resize all 14 together, with one Ctrl+Z to put them back. Hide it, and all 14 disappear from the 3D view. Press Play, and every ball still rolls on its own with physics. Save, open again, and the group is there. Export for Unity, and the balls sit under one parent called "Balls" in Unity's Hierarchy.

## 2 Goals, non-goals, anti-goals
Goals:
- Make a group from what is picked (Ctrl+G, or a button), or an empty one.
- Rename a group (double-click its row, or its Name box in the Inspector).
- Groups inside groups.
- Drag rows into a group, out of it, between groups, and up and down to change the order.
- Show or hide a whole group.
- Click a group to pick everything in it, so the existing handles move, turn and resize it as one.
- Ungroup (Ctrl+Shift+G): the things stay where they are, the folder goes.
- Every change is one History line; groups are saved in the scene file.
- Model export for Unity (.fbx and .glb) and the whole-scene .glb keep the groups as parent nodes.
- Docs, the Glossary, Keyboard shortcuts, hover notes, the changelog and a release note.

Non-goals (this round):
- Copy and paste of models (another piece of work is fixing it now). Once both are in, pasting a copied group can make a new group; that is a follow-up.
- Logic boxes that act on a whole group ("Every thing in group").
- Animating a group as one thing on the Timeline.
- Groups in the Godot, Unreal and USD exports (they stay flat, as now).
- Locking a group so it can't be picked.

Anti-goals (worse even if it works):
- A group that changes where anything is. Making, nesting, ungrouping or deleting a group never moves a thing.
- Older scenes that open differently. A scene with no groups looks exactly as it does now.
- Drags in the list that drop something somewhere you didn't mean with no way back: every drop is one Ctrl+Z.

## 3 Constraints (what the code does now)
- The list is `EditorApp::model_list` in `apps/terraforge/src/modeling/panels.rs:29`. It has fixed headings: Models, Objects, Character, Sounds, Ground. Rows are buttons; Shift+click adds to the pick.
- What can be picked is `Thing` in `apps/terraforge/src/things.rs:34`: a model, a placed object, the character, a bone, a placed sound. Several picked things already move, turn and resize together around their middle (`things_pivot`, test `group_turns_around_the_mean`), and mixed picks show only the handles they can all use (`mixed_picks_show_what_all_can_do`).
- Models keep a world place (`tf_model::Transform`, `crates/tf_model/src/model.rs:11`); there is no parent. Placed objects keep x, z, sink, yaw and size (`crates/tf_scatter/src/placements.rs:10`) and only turn around up.
- Physics settings are per model under `model:<id>` (`apps/terraforge/src/physics_ui.rs:44`), and Logic behaviours are per thing too (`tf_logic::Behaviours`, `crates/tf_logic/src/node.rs:316`). Both read the thing's world place.
- Picking is undoable: `things_pick_step` snapshots `ModelDoc` (`things.rs:668`). `ModelDoc` (`apps/terraforge/src/modeling/mod.rs:25`) is the Models part of the undo history.
- Models are saved in the scene file's `models/models.json` (`apps/terraforge/src/project/sections.rs:737`).
- A model's Shown/Hidden only changes drawing (`modeling/mod.rs:312`). Placed objects and sounds have no Shown/Hidden today.
- Model export writes a flat list of models (`export_models`, `modeling/mod.rs:1064`; `tf_model::export` and `tf_model::fbx`). The whole-scene .glb puts placed objects under one `Objects` node (`apps/terraforge/src/export_scene.rs`); its nodes can have parents (`crates/tf_export/src/scene.rs:37`).
- egui 0.38 drag and drop is already used for paint layers (`terrain_tools.rs:783`).
- Ctrl+G and Ctrl+Shift+G are free (`apps/terraforge/src/help/keys.rs`). Plain G shows the "old move key" message, so it stays as it is.
- Work open on the same repo: PRs 95 (terrain graph), 97 (Drop Motion), 98 (performance budgets), 99 (guided tutorials), and the copy and paste fix. This work keeps to new files where it can; the shared lists (keys, Glossary, changelog) only get added lines.

## 4 The big choice: folder or parent?
See [the picture](2026-12-20-scene-groups-folder-or-parent.png).

A. **A folder that picks together (chosen).** A group is a named, ordered list of things in the scene list. Each thing keeps its own place in the world. Clicking the group picks everything in it, and the handles that already move several picked things move it as one.
- Gains: no stored place changes meaning, so physics, Play, the Logic graph, the Timeline, painting, Boolean modifiers and the handles all keep working untouched. A ball pushed by physics in Play still rolls on its own. Old scenes need no converting. Deleting or ungrouping a group can't move anything. It is small enough to build and test well.
- Costs: the group itself has no place, so it can't be keyed on the Timeline or moved by a Logic box as one thing. Its "place" in the Inspector is the middle of what it holds.

B. **A real parent (Unity's way).** Things store their place relative to the group, and moving the group carries them.
- Gains: matches Unity's Hierarchy exactly; a group can be animated.
- Costs: every part that reads a place (physics, Play, Logic, Timeline, painting, Boolean, the handles, every exporter) has to work out parent places. In Play, a ball pushed by physics fights its parent, the same trouble Unity has with a Rigidbody under a moving parent. Every saved scene needs converting. Objects only turn around up, so a tilted parent can't hold them.

Why A: it gives the owner everything they asked for (organise, group, move together) without changing how anything moves. If animating a group is wanted later, B can be added on top of A, because A's data (who is in which group) is what B needs too. Exports still give Unity the parent it expects: see section 5.9.

## 5 Design
See [the list mockup](2026-12-20-scene-groups-list.png).

### 5.1 What a group can hold
Models, placed objects and placed sounds, mixed. Not the character, because there is only one, its bones are listed under it, and its place comes from the Timeline in Animate. Not the ground. A thing is in at most one group.

### 5.2 Where groups show in the list
A **Groups** heading at the top of In the scene, with each group's row: an open/shut arrow, Shown/Hidden, its name, and a count ("14 models", "4 objects, 2 sounds"). Inside an open group, its things and groups are listed in order, indented one step for each level. The Models, Objects and Sounds headings below list only what is not in a group. Why the top: one rule for where to look ("grouped things are under Groups"), and the long kind lists get shorter as you group.

### 5.3 Making, renaming and removing
- **Group the picked things** (Ctrl+G, a button at the top of the list, and a Group button by Duplicate and Delete in the Inspector): makes a group around the picked models, objects and sounds, and picks the new group. If every picked thing's name starts the same ("Ball (even triangles)"), the group is called that with "group" after it; otherwise "Group 1", "Group 2". If the picked things were all in one group, the new group goes inside it. Picked groups go inside the new one.
- **New empty group**: for setting up folders first.
- **Rename**: double-click the row to type, or the Name box in the Inspector. Enter keeps it, Esc puts it back. One History line.
- **Ungroup** (Ctrl+Shift+G, and in the Inspector): the group's things and groups move up one level, in the same place in the order. Nothing moves in the world.
- A group that ends up empty because its things were deleted goes away by itself, so the list never fills with empty folders. An empty group you made on purpose stays until something is taken out of it.

### 5.4 Nesting and dragging
- Drag any row by its name. Drop on a group's row to put it in that group (at the end). Drop between two rows to put it there (in that group, at that place). Drop on the "Drop here to take it out of its group" strip, shown only while dragging, to take it out of every group.
- If the dragged row is picked, every picked row goes with it.
- While dragging, the target group's row lights up and a line shows where it will land. Dropping a group into itself or into a group inside it does nothing and says why in the status bar.
- Groups go up to 8 levels deep, so the rows stay readable.
- Each drop is one History line, like "Put 3 models in Balls".

### 5.5 Picking
- **Click a group's row**: picks everything in it, groups inside included, and marks the group as picked (the Inspector shows the group). Shift+click adds it to what is picked.
- **Click a thing's row inside a group**: picks just that thing, as now.
- **Click a ball in the 3D view**: picks just that ball, as now. The Inspector then shows "In the group Balls" with a **Pick the whole group** button. Why: editing one ball stays one click, and the group is one more click away. This is how Blender and Unity behave.
- **Shift+click a ball in the 3D view** (the owner's choice): adds its whole group to what is picked. Shift+click again on a ball whose group is picked adds the group around that one. A thing in no group is added on its own, as before.
- Picking stays one History line, as now.

### 5.6 Moving, turning and resizing together
Nothing new is needed: a picked group is several picked things, and the handles already move, turn and resize several things around their middle as one drag and one undo step. If the group holds placed objects, it turns only around up and resizes evenly, as mixed picks do now.

### 5.7 Showing and hiding
Each group has its own Shown/Hidden. A thing is drawn when it and every group around it are shown. Showing a group again brings back exactly what was shown before (a ball you hid on its own stays hidden). For models this is the same as their own Shown button. For placed objects and sounds it is new: a hidden group's objects and sounds are left out of the 3D view. Play and exports are unchanged by hiding, as they are for models now. One History line each time.

### 5.8 The Inspector when a group is picked
- Heading "Group: Balls", then Name, then what it holds ("Holds 14 models: 10 here, 4 in Back row").
- Buttons: Hide the group (or Show), Ungroup, Duplicate, Delete.
- **Duplicate** copies every model in the group into a new group named "Balls 2", right after it, and picks the copies. Placed objects and sounds in it are copied too.
- **Delete** deletes everything in the group and the group, as one History line. Ungroup is the way to drop only the folder; the hover note says so.
- Then the usual sections for the picked things. Copy settings to other models works as now, so you can set physics on one ball and copy it to the rest of the group.

### 5.9 Exports
- **Model export (.fbx and .glb)**: each group whose models are exported becomes an empty parent node with the group's name, placed at the middle of its models, and each model sits under it at the same world place. Groups inside groups become parents inside parents. Unity's Hierarchy then shows the same folders. Models not in a group stay at the top, as now.
- **Whole-scene .glb**: placed objects in a group go under a node with the group's name inside `Objects`.
- Godot, Unreal and USD exports stay flat this round (non-goal).

### 5.10 Logic graph
Unchanged. Behaviours stay on things, and every thing keeps its own place, so "Me", Move by, Push and physics work as now. A group is not something a Logic box can name in this round.

### 5.11 Undo and saving
- Groups live in `ModelDoc` with the models, so every group change, pick and drop is one History line, and undo brings back membership with the things. If a deleted object comes back with Ctrl+Z, it comes back into its group.
- Saved in `models/models.json` as a new `groups` field that older files don't have (they open with no groups). Which groups are open or shut is saved too, but opening and shutting is not a History line, because it changes nothing in the scene.

## 6 How it is built
- New `apps/terraforge/src/scene_groups.rs`: the group data (id, name, shown, open, an ordered list of members, each a model, object, sound or group), and the pure work on it (make, ungroup, move a row, rename, prune members that no longer exist, who is in what, what is drawn), with unit tests. New `scene_groups/list.rs` for the list rows and drag and drop.
- Small hooks: a `groups` field on `ModelDoc`, the rows in `model_list`, Ctrl+G and Ctrl+Shift+G in Model mode's keys, the Inspector heading, drawing checks for hidden groups, the save field, and the two exporters (an optional parent list beside `ExportObject`).
- Tests: grouping and ungrouping never move anything; nesting and the 8-level limit; a group can't be dropped into itself; a drop is one History line and undo puts it back; picking a group picks everything inside; hiding keeps each thing's own Shown; old scene files load with no groups and a saved scene loads its groups; deleted things leave their group; the .glb and .fbx writers put models under their group's node at the same world place.
- Checks: cargo fmt, clippy with warnings as errors, the workspace tests, and the app run on the cloud computer for screenshots of the real list.

## 7 Choices for the owner
1. **Clicking a grouped ball in the 3D view**: picks just that ball, with Pick the whole group in the Inspector (suggested, because editing one ball stays one click), or picks the whole group, with a double-click to go inside (Figma's way, quicker for moving sets around).
2. Everything else as written above, or changes.

## 8 What changed while building
- Shift+click in the 3D view picks a grouped thing's whole group (the owner's choice), so a single grouped thing can be added to a pick from the list, not from the 3D view.
- Duplicate on a group copies its models only, as Duplicate in Model mode copies models only; placed objects and sounds in the group are not copied. It is one History line: it runs the usual Duplicate, then adds the new group and renames that History line (`History::relabel_last`), so later fixes to Duplicate (such as copying physics) reach groups too.
- The Models, Objects and Sounds headings say "Every model is in a group" (and the like) when everything of that kind is in a group.
- The Inspector for a group offers Paste settings onto its models and Export its models, instead of the "Copy settings to other models" section in the mockup, because pasting is the step that reaches the whole group.
- Things in a hidden group can't be clicked in the 3D view, the same as hidden models.
