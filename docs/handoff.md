# Handoff

## Last updated

2026-12-18, by the Documentation agent, branch `shared-gizmos` (from main 7fd16ba). Nothing committed.

## Goal

One set of move, turn and resize handles for models, placed objects, the character and its bones;
Model mode as the one place to set up the scene (bring models in, sculpt ground); posing keyed on
the Timeline.

## Mode

Unattended (Eden typed "unattended on").

## Done

- Design approved: docs/design/2026-12-18-shared-gizmos-design.md; decisions in docs/decisions-log.md.
- Build spec written: docs/design/2026-12-18-shared-gizmos-spec.md (8 steps).
- Docs written ahead of the code: docs/GIZMOS.md, and edits to MODELING.md, TIMELINE.md,
  CHARACTERS.md, DESIGN.md (roadmap).

## In progress

Nothing. No code has been changed.

## Next step

Build step 1 of the spec (`apps/terraforge/src/gizmo.rs` with its 14 tests), then steps 2 to 8 in
order, one commit each, `cargo test --workspace` and `cargo clippy --workspace` passing after each.

## Waiting on the user

- Proposals P1 to P14 in docs/decisions-log.md need approval (the spec follows them meanwhile).
- Q1. Bone picks as undo steps: (a) suggested: add `ModelDoc.picked_bone`, kept in step with
  `chars.selected_bone`; (b) bone picks are not undo steps.
- Q2. The Ground row in the In the scene list: (a) suggested: `ModelDoc.picked_ground`, an undo
  step like other picks; (b) the row only switches the Inspector, no undo step.
- Q3. Sculpt ground's number key in Model mode: (a) suggested: none, hover says "No number key in
  this mode."; (b) leave the hover saying "Key: 2"; (c) give it a new key 8.

## Where things are

- Spec, design: docs/design/. Feature doc: docs/GIZMOS.md.
- Model mode: apps/terraforge/src/modeling/. Characters: apps/terraforge/src/characters/.
  Timeline: apps/terraforge/src/timeline/ and crates/tf_timeline. Scene glTF: crates/tf_export.

## Watch out

- The docs above describe the feature as built; until step 8 they are ahead of the code.
- Number keys come from fixed strings in `Tool::key` (app.rs), not shelf order.
- `ui_scale` is already egui's zoom; do not multiply gizmo sizes by it again.
- Ten exhaustive `match`es on `TrackKind` need a Pose arm (listed in the spec, step 7).
