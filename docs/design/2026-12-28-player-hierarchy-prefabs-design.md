# The player, the hierarchy and prefabs (design)

Asked for on 2026-12-28: place, see and adjust the player and every one of its values; a
Unity-style hierarchy where anything in a scene is easy to find and adjust; prefabs and a prefab
drawer, so anything can be saved down to the Logic that drives it and copied into other scenes.
The owner chose **linked copies** (Unity's way): change a copy, press Apply, and the prefab and
every other copy follow.

Pictures: `player-hierarchy-prefabs/` 1 to 5.

## What was there

- `tf_play::PlayerSettings` held every value the player plays with, but no screen showed them and
  scenes didn't save them. First-person play started wherever the editing camera was.
- The character (`Thing::Character`) could be placed with the gizmo in Model mode; Third-person
  walked from there.
- New scenes put the player's walking on **The player** as Logic boxes (`player_code`), with
  public fields for its speeds.
- In the scene had groups (folders that pick together), eyes and Ctrl and Shift picking. Scene
  mode's list also had Terrain, Sky, Look and Water, and a search box.
- No prefabs. Library objects already shared their physics and rules between copies ("Every X").
- Copy and Paste carried a model's physics, rules and painting (`ModelExtras`).

## Slices

1. **The player** (with 2 in the same PR): a Player row first in In the scene; the character is
   its body and shares its place; with no character the view draws its outline, eyes and facing;
   its Inspector has Plays as, Starts, Body, Movement, Camera and Logic; saved as the `player`
   scene section; play starts at the player. Older scenes keep starting where the camera is.
2. **Logic in every Inspector**: each set of rules on a thing, its public values to change there,
   Open and Add rules.
3. **The hierarchy**: search in Model mode too, kind filters, World rows in Model mode, icons, a
   right-click menu, double-click to frame, the 3D view's pick scrolls the list.
4. **Prefabs and the drawer**: Save as prefab, a Prefabs tab beside the Library, drag copies in,
   prefabs carried inside scene files.
5. **Linked copies**: each part of a copy (shape, materials, painting, physics, Logic) follows its
   prefab or is changed here; where a copy stands is its own; Apply, Revert, Unlink, an orange dot
   on changed copies; Export and import `.tfprefab` files.

## Choices and why

- **The player's place is the character's place.** One place for one thing: the character is the
  player's body, so two places would let them drift apart and Play would jump the body.
- **Movement edits the Player movement fields** when the player has its rules as boxes, so the
  Inspector and Logic never disagree. Older scenes edit the built-in values.
- **Groups stay folders**, as chosen on 2026-12-20; prefab copies are folders that remember their
  prefab, so physics, the Timeline and Logic keep working on each thing.
- **Skipped**: Unity's separate prefab editing stage (here you change any copy and Apply), and
  overrides of single numbers (each part of a copy follows or is changed).
