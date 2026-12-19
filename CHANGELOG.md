# Changelog

Newest first. One line per change.

## 2026-12-19

- Added: Mac (Apple silicon) disk image and Linux (x64) AppImage built and checked beside the Windows installer by one Release workflow, which replaces the Windows release workflow; each platform's file goes on the release by itself, so one failed build does not hold back the others, .github/workflows/release.yml, packaging/macos/, packaging/linux/, packaging/icons/terraforge.png (issue #56)
- Added: the updater installs updates on Mac (swaps TerraForge.app for the one in the new disk image) and Linux (replaces the AppImage file), and offers the releases page when it can't write there, apps/terraforge/src/updater.rs, packaging/macos/apply-update.sh, packaging/linux/apply-update.sh
- Added: on Mac and Linux the packaged app starts in Documents/TerraForge, as the Windows shortcut does; `terraforge --version` prints the version, apps/terraforge/src/start_folder.rs, apps/terraforge/src/main.rs
- Added: Mac signing and notarising switch on by themselves once the five Apple secrets exist (README, "Sign the Mac app")
- Changed: on a Mac, MP4 export also finds ffmpeg in Homebrew's folders, crates/tf_movie/src/lib.rs
- Added: README install steps for Mac and Linux, and how to build their packages

- Added: the app tester (`cargo monkey`): runs TerraForge with no window and uses every button, box, slider, text box and shortcut in every mode in random orders, stops at the first crash or broken check, and cuts it down to the fewest steps; it finds the New clip from the pose crash in under a minute with that fix taken out, apps/terraforge/src/monkey/, docs/TESTING.md
- Added: Checks workflow on every pull request and push to main (formatting, clippy, all tests, 4 minutes of the app tester); the Windows release runs it with 10 minutes of the app tester before building the installer, .github/workflows/checks.yml, .github/workflows/windows-release.yml
- Fixed: copying a ground paint layer and then undoing crashed the app; the brush kept pointing at the layer that undo took away (found by the app tester), apps/terraforge/src/terrain_tools.rs, apps/terraforge/src/app.rs
- Changed: open and save dialogs go through one place, so tests answer them without a window; clippy warns on `rfd::FileDialog::new`, apps/terraforge/src/file_dialog.rs

## 2026-12-18

- Changed: Model mode's Inspector (Whole models and Edit shape) uses labelled sections, one open at a time, apps/terraforge/src/modeling/panels.rs
- Changed: Characters mode (Pose and Play steps, clip tools) and texture painting use labelled sections, one open at a time, apps/terraforge/src/characters/, apps/terraforge/src/texture_paint/panels.rs
- Changed: version 0.5.0, with the New clip from the pose crash fix and the interface work below in one release, Cargo.toml
- Changed: Model, Animate and Pose use Q W E R T for Select, Move, Turn, Resize and Move-turn-resize; X swaps world and local handles, Z swaps the pivot; Move gets flat-move squares and Turn a free-turn ball; while dragging, X, Y or Z keep to an axis, Shift moves finely, Esc or a right click puts everything back; Extrude is Ctrl+E and Delete deletes, apps/terraforge/src/gizmo.rs, apps/terraforge/src/modeling/keys.rs, docs/GIZMOS.md, docs/MODELING.md, docs/TIMELINE.md
- Added: rig controls in the Pose tool: IK or FK per arm, leg and back, squares for hands, feet and the top of the back, diamonds for the bend, a ground ring under the hips and circles on bones turned one by one; IK feet stay planted, crates/tf_anim/src/controls.rs, apps/terraforge/src/characters/rig_controls.rs, docs/CHARACTERS.md
- Changed: Scene mode (Look, Select, Prepare models, Render images), Animate mode, Terrain (Sculpt, Paint ground, Scatter, Paint plants, lakes and rivers), Sky and Weather, Materials and Textures Inspectors use labelled sections like Effects, apps/terraforge/src/look_ui.rs, apps/terraforge/src/timeline/inspector.rs, apps/terraforge/src/terrain_tools.rs, apps/terraforge/src/weather_ui.rs, apps/terraforge/src/materials.rs, apps/terraforge/src/textures.rs
- Fixed: in Paint texture, adding a fill layer or smart material, hiding a layer or moving a slider now shows on the model at once; the painting Inspector stays narrow and the status bar lists the painting keys, apps/terraforge/src/texture_paint/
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
