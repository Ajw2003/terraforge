# Handoff

## Last updated

2026-12-18, by the Documentation agent, branch `shared-gizmos` (from main 7fd16ba). Code steps 1 to
7 are committed (latest ee90113). The step 8 doc changes are not committed yet; the Manager commits.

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

## In progress

Nothing.

## Next step

The Manager commits the step 8 docs and decides what comes next (review, merge into main).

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
- `ui_scale` is already egui's zoom; do not multiply gizmo sizes by it again.
- The Move/Turn/Resize hint in the bottom bar (`modeling/keys.rs`) says "Inspector: keep to X, Y or
  Z", but **Keep to** is in the tool options strip above the view, not the Inspector.
- The turn readout names world axes only, so a Local ring not lined up with the world reads
  "around the view".
