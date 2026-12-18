# Changelog

Newest first. One line per change.

## 2026-12-18

- Fixed: clicking New clip from the pose in Characters mode crashed the app; the clip list looked up the new clip in the list it read before the click. Copy this clip on the last clip crashed the same way, apps/terraforge/src/characters/clip_edit.rs
- Added: Unity: Import the sample scene button on Start here and Import and save, and TerraForge > Import the sample scene; one press copies the sample into Assets and imports it, unity/com.terraforge.companion/Editor/TerraForgeWindowPages.cs
- Added: Unity TerraForge window rebuilt as pages (Start here, Import and save, Sky and weather, Water, Look, Objects, Plants, Ground paint, Particle effects, Pictures, Library models, Settings), with a project checklist that fixes URP, Linear colour, water depth and the look feature, and a step-by-step guide at the top of each page; menu TerraForge > Open TerraForge window, unity/com.terraforge.companion/Editor/TerraForgeWindowPages.cs
- Added: Unity tutorials for every job, unity/com.terraforge.companion/Documentation~/Tutorials.md
- Fixed: Unity water and look check: the test ground came out darker than TerraForge's (colour set without the linear conversion), and ink water and the river colour were missing from the pictures (water settings now applied before rendering), unity/TestProject/Assets/Editor/WaterLookCheck.cs, unity/com.terraforge.companion/Runtime/Water/TerraForgeWaterBody.cs
- Changed: merged main into shared gizmos; Pose-tool handle drags and Model-mode bone drags, angle sliders and Reset key the clip being edited at the play head (main's clip editor) instead of waiting while a clip shows; Keyboard shortcuts list gains Animate's tool keys, G / R / S and Ctrl snapping; Glossary gains Handles, apps/terraforge/src/characters/, apps/terraforge/src/things.rs, apps/terraforge/src/modeling/view.rs, apps/terraforge/src/help/, docs/CHARACTERS.md, docs/MODELING.md, docs/GIZMOS.md, docs/decisions-log.md
- Fixed: after the final review: World-space Resize on a turned model shows only the even-resize square; a Pose-tool bone pick in Characters mode also sets Model mode's bone pick and a click on a handle keeps it; Model-mode bone drags wait while a clip is showing; typing in an Inspector number box makes one History line per edit; undoing a character bring-in restores the body type and Characters view; the bottom-bar hint reads "Strip above the view: keep to X, Y or Z", apps/terraforge/src/things.rs, apps/terraforge/src/characters/view.rs, apps/terraforge/src/modeling/, apps/terraforge/src/history.rs, docs/GIZMOS.md, docs/MODELING.md, docs/CHARACTERS.md
- Added: shared gizmos: arrows move, rings turn and squares resize models, placed objects, the character and its bones, in Model, Characters (Pose tool) and Animate mode, with World / Local and Ctrl snapping; dragging anywhere still works, apps/terraforge/src/gizmo.rs, apps/terraforge/src/things.rs
- Added: Model mode's In the scene list (Models, Objects, Character with its bones, Ground), Inspector rows for placed objects, the character and bones, and Sculpt ground in Model mode's Tool shelf, docs/MODELING.md
- Added: the character's saved place in the scene (`place` in character.json; older files load without one), docs/CHARACTERS.md
- Added: File > Bring in a model... and Bring in as a shape only... in Model mode, drag and drop in Model mode, and Make an editable copy for placed objects, crates/tf_model/src/import.rs, docs/MODELING.md
- Added: Animate mode Tool shelf (Look, Select, Move, Turn, Resize); dragging keys Place tracks at the play head, docs/TIMELINE.md
- Added: Pose tracks (bone turns by name) keyed by turning or moving a bone in Animate mode, played over clips and baked into the whole-scene glTF; not sent to Unity yet, crates/tf_timeline/src/pose.rs, docs/TIMELINE.md, docs/EXPORT-SCENE.md
- Changed: docs checked against the built code (step 8 of the shared gizmos spec), docs/GIZMOS.md, docs/MODELING.md, docs/TIMELINE.md, docs/CHARACTERS.md, docs/SELECTION.md, docs/UI-RULES.md, docs/EXPORT-SCENE.md, docs/TERRAIN.md, docs/DESIGN.md, docs/handoff.md
- Added: builder choices in steps 3 to 7, docs/decisions-log.md
- Added: build spec for shared gizmos, one-place scene editing, bringing models in and Pose tracks, docs/design/2026-12-18-shared-gizmos-spec.md (not built yet)
- Added: feature doc for the move, turn and resize handles, docs/GIZMOS.md (describes the feature as it will be once built)
- Changed: Model mode, Timeline, Characters and roadmap docs describe the planned handles, In the scene list, bringing in, character place and Pose tracks, docs/MODELING.md, docs/TIMELINE.md, docs/CHARACTERS.md, docs/DESIGN.md
- Added: shared gizmos design and its decisions, docs/design/2026-12-18-shared-gizmos-design.md, docs/decisions-log.md
