# Handoff

## Last updated

2026-12-18, by the Implementation agent, branch `shared-gizmos` (from main 7fd16ba). Steps 1 to 8
are committed, and so are the six fixes after the final review (decisions log, "Fixes after the
final review"). origin/main (6ee36e4) is merged in (decisions log, "Merging main into shared
gizmos").

## Goal

One set of move, turn and resize handles for models, placed objects, the character and its bones;
Model mode as the one place to set up the scene (bring models in, sculpt ground); posing keyed on
the Timeline.

## Mode

Unattended (Eden typed "unattended on").

## Done

- Design: docs/design/2026-12-18-shared-gizmos-design.md. Build spec: docs/design/2026-12-18-shared-gizmos-spec.md.
- Steps 1 to 7 built: `gizmo.rs` (handles), `things.rs` (pickable things, drags, Animate keys),
  In the scene list and Inspector rows, character place, Sculpt ground in Model mode, bringing
  models in (`tf_model::import`), Pose tool handles, Animate Tool shelf, Pose tracks.
- Step 8: docs checked against the code and fixed: GIZMOS.md, MODELING.md, TIMELINE.md,
  CHARACTERS.md, SELECTION.md, UI-RULES.md, EXPORT-SCENE.md, TERRAIN.md, DESIGN.md (roadmap),
  CHANGELOG.md, this file.
- Decisions: P1 to P14 and Q1 to Q3 accepted by the Manager; builder choices for steps 3 to 7
  logged in docs/decisions-log.md.
- Fixes after the final review: World-space Resize on a turned model shows only the middle square;
  a Pose-tool bone pick also sets Model mode's bone pick (a click on a handle keeps it); Model-mode
  bone drags wait while a clip shows; a typed Inspector number is one History line; undoing a
  character bring-in puts back the body type and Characters view (`Snapshot.character_view`); the
  bottom-bar hint names the strip above the view.
- Merged origin/main: Pose-tool handle drags and Model-mode bone changes key the clip being edited
  at the play head through main's `set_shown_pose`, instead of waiting while a clip shows; the
  Keyboard shortcuts list and Glossary include the new tools, keys and handles.

## In progress

Nothing.

## Next step

The Manager decides what comes next (open the pull request into main; nothing is pushed).

## Waiting on the user

Nothing from the docs. Not shown by the code: whether the manual checks in the spec were run
(step 2: drag anywhere with Axis X; step 4: Palace Levy brought in with 23 bones; step 7: the
design's success example end to end).

## Where things are

- Spec, design: docs/design/. Feature doc: docs/GIZMOS.md.
- Handles: apps/terraforge/src/gizmo.rs. Pickable things, drags and Animate keys:
  apps/terraforge/src/things.rs.
- Model mode: apps/terraforge/src/modeling/. Characters: apps/terraforge/src/characters/.
  Timeline: apps/terraforge/src/timeline/ and crates/tf_timeline (Pose keys in `pose.rs`).
  Bringing in: crates/tf_model/src/import.rs. Scene glTF: crates/tf_export.

## Watch out

- Number keys come from fixed strings in `Tool::key` (app.rs), not shelf order;
  `Mode::tool_for_key` finds the tool for a key.
- Hover notes go through `.note(...)` (crate::help::Note); clippy.toml forbids `on_hover_text`.
- A new shortcut needs a row in `help/keys.rs`; its tests check tool keys per mode.
- `ui_scale` is already egui's zoom; do not multiply gizmo sizes by it again.
- The turn readout names world axes only, so a Local ring not lined up with the world reads
  "around the view".
