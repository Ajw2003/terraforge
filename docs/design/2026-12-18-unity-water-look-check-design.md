# Design: Unity water and look check
Date: 2026-12-18. Mode: standard. Size: full. Approved by Eden on 2026-12-18.

## 1 Intent
TerraForge's water export (water.json + Runtime/Water) and look export (look.json + Runtime/Look, the TerraForge Look renderer feature and its shaders) have never been compiled or opened in real Unity (docs/WATER.md:143, docs/LOOKS.md:91, unity/com.terraforge.companion/README.md:156). Eden asked to get the remaining Terra Forge work done. Success: the C# and shaders compile against real Unity 2022.3 / URP 14 and Unity 6 / URP 17 in CI on every change, the four real problems research found are fixed (plus one small leak), and Eden can open a ready test project and press one menu item to see the water and looks working, with a written report and pictures.

## 2 Goals, non-goals, anti-goals
Goals
- A GitHub Actions check that compiles the whole companion package (Runtime and Editor) against Unity's real assemblies, for 2022.3 and 6000.0, with no Unity licence.
- A GitHub Actions check that compiles every TerraForge shader in the package against URP's real shader library.
- Fix: water depth in the Game view, Look feature in Unity 6 Compatibility Mode, Look Lit DepthNormals pass, water depth on OpenGL, water mesh/material leak on rebuild.
- One menu item that sets up a URP project for TerraForge (the manual steps in docs/WATER.md "Unity" and docs/LOOKS.md "Unity").
- A small Unity test project in the repo with sample water.json and look.json, and a check menu item that writes a report and pictures.
Non-goals
- Running the Unity Editor in CI (needs a licence; Eden's to decide later).
- GLES2 support (deprecated in 2022.3, removed in Unity 6); documented only.
- Water/Look Lit lighting without TerraForge Weather; documented only.
- SRP Batcher compatibility for water.
Anti-goals
- A CI job so slow or heavy that it eats the account's Actions minutes or storage (artifact storage is already full: no uploaded artifacts).
- Changing the water.json or look.json formats (Rust and C# already match).
- Breaking the Windows release workflow.

## 3 Constraints
- Research log: /mnt/project-files/.task-notes/cmsg_012dcUXC4HcNP5frCCrPfxbrEJE95QTTvvys5ufPiac3eB/research-unity-check.md.
- GameCI images: unityci/editor:ubuntu-2022.3.76f1-base-4.0.0 and ubuntu-6000.0.87f1-base-4.0.0; editor at /opt/unity. The 2022.3 image has Unity-built URP/Core/Timeline/2D Sprite DLLs in Editor/Data/Resources/PackageManager/ProjectTemplates/libcache/com.unity.template.universal-2d-*/ScriptAssemblies, and Roslyn at Editor/Data/DotNetSdkRoslyn/csc.dll run by Editor/Data/NetCoreRuntime/dotnet. The 6000.0 image is not inspected yet.
- Runtime asmdefs compile against .NET Standard 2.1; editor-only asmdefs against the .NET Framework profile (research §1).
- Unity uses FXC for desktop graphics APIs (Unity manual, shader compilation).
- Core packages are fixed to the editor's version; package.json's URP 14.0.8 is effectively ignored.
- Findings with source lines: water depth (URP 14 UniversalRendererData.cs:182, UniversalRenderer.cs:688,711-727; TerraForgeWater.shader:31,281,289); Unity 6 compat (UniversalRenderPipelineGlobalSettings.cs:102-107,204; TerraForgeLookFeature.cs:46-51,64-96; ScriptableRenderPass.cs:716-719); DepthNormals (TerraForgeLookLit.shader:30,99,149; DepthNormalOnlyPass.cs:22); OpenGL depth (TerraForgeWater.shader:251-254); leak (TerraForgeWater.cs:60,69,102).
- The repo's glslang shader tests (crates/tf_look/src/lib.rs:180-246, crates/tf_material/src/tests.rs:306-389) use stand-ins and stay as they are.
- Four other branches change the repo at the same time; rebase on main before merging; fmt, clippy and all tests must pass.

## 4 Approaches
A. CI compile with Unity's own built DLLs and Unity's own compiler, plus FXC shader compile on a Windows runner with URP headers from packages.unity.com; fix the problems; one-click URP setup; test project with check menu.
  Gains: real-API compile on every push, faithful shader compiler, fixes found problems, Eden's part is one click. Costs: two new CI jobs (Linux docker pull, a few minutes; Windows FXC job), some C# editor code.
B. Compile URP from source in CI instead of using the built DLLs.
  Gains: exact package versions. Costs: much more fragile (GUID refs, Burst/Collections, defines), slower, little extra value since core packages are pinned to the editor anyway.
C. No CI; only fix the problems and hand Eden a test project.
  Gains: least work. Costs: no protection against future breakage; every Unity mistake found only by Eden by hand.
Recommended: A, because it catches compile errors without Eden or a licence, uses Unity's real compiler and assemblies, and leaves Eden only the visual check that truly needs the Editor.

## 5 Decided
CI
- New workflow .github/workflows/unity-check.yml, on push and pull_request touching unity/** or the workflow or its scripts, plus workflow_dispatch. Never uploads artifacts. (Manager's call)
- Job "compile C#" (ubuntu-latest), matrix 2022.3.76f1 and 6000.0.87f1: docker pull the GameCI base image, copy out the Unity DLLs, built package DLLs and Roslyn, then compile TerraForge.Companion (with and without UNITY_EDITOR), TerraForge.Companion.Editor (with and without TERRAFORGE_2D_SPRITE) and the test project's editor scripts, with Unity's csc, LangVersion 9, Unity's standard editor defines for that version. Warnings shown, errors fail. If the 6000.0 image has no built package DLLs, that leg compiles URP, Core and their dependencies from the image's BuiltInPackages and bundled tarballs instead, with continue-on-error, and says so in its log. (Manager's call)
- Job "compile shaders" (windows-latest), matrix URP 14 (from 2022.3) and URP 17 (from 6000.0): download com.unity.render-pipelines.core and .universal from packages.unity.com at the editor's exact version, or else the newest with the same major.minor (printed; no same major.minor fails the leg); extract every HLSLPROGRAM pass (with HLSLINCLUDE) from each .shader in the package; compile each pass's vertex and fragment stage with FXC for SHADER_API_D3D11, default keywords plus each multi_compile/shader_feature keyword on its own, with Unity's built-in macros (UNITY_VERSION, SHADER_TARGET, SHADER_STAGE_*, SHADER_API_DESKTOP). Scripts live in unity/tools/ci/. (Manager's call)
Fixes
- Water depth: a new menu item **TerraForge > Set up URP for TerraForge** (Editor). If the project has no URP asset it creates one plus a Universal Renderer under Assets/Settings/TerraForge and assigns it to Graphics and every quality level; otherwise it changes the Graphics default asset and every URP asset used by any quality level. On each asset: Depth Texture and Opaque Texture on. On every UniversalRendererData in each asset's renderer list: Depth Texture Mode = After Opaques, and the TerraForge Look feature added if missing. With Undo. TerraForgeWater logs one clear Console warning, naming the menu item, when the active renderer's depth texture is off or depth is copied after transparents (Force Prepass and After Opaques are fine). (Manager's call)
- Unity 6 Compatibility Mode: TerraForgeLookFeature keeps the URP 14-style SetupRenderPasses/OnCameraSetup/Execute path compiled under Unity 6 too (obsolete warnings suppressed locally), so it draws whether render graph is on or off. (Manager's call)
- Look Lit: add DepthNormals (and keep DepthOnly) passes matching URP Lit's, so Look Lit objects get outlines with SSAO, decals or deferred. (Manager's call)
- Water on OpenGL: when UNITY_REVERSED_Z is not set, remap raw depth with lerp(UNITY_NEAR_CLIP_VALUE, 1, depth) before rebuilding world position. (Manager's call)
- Water rebuild leak (lowest priority): destroy the previous generated mesh and material before building new ones. (Manager's call)
Test project
- unity/TestProject, pinned to Unity 2022.3.76f1 with URP 14 (what package.json targets): Packages/manifest.json with the companion as a local file: package and URP; Assets/TerraForgeSamples/water.json and look.json written by a Rust test from a small sample scene (one lake, one river; one look per preset), refreshed with TF_UPDATE_UNITY=1 like LookPresets.cs. Opening it in Unity 6 upgrades the copy. (Manager's call)
- Editor menu **TerraForge > Run water and look check** in the test project: runs the setup menu, builds a scene with simple ground, the water from water.json, TerraForge Weather and TerraForge Look, checks every TerraForge shader with ShaderUtil.ShaderHasError, renders the camera to PNG once per look preset (Natural = look off) with realistic water, plus one Ink on paper picture with ink water (seven PNGs), and writes report.txt (Unity and URP versions, Look feature path used, shader results, picture list) and the PNGs to unity/TestProject/CheckResults/ (git-ignored). Also runnable with -batchmode -executeMethod by anyone with a licence. (Manager's call)
Docs
- docs/WATER.md, docs/LOOKS.md, the package README and README: replace "not yet tested" with what CI checks now, the setup menu item, the test project steps, GLES2 and no-weather limits. (Manager's call)

## 6 Left to the builder
- Exact define lists, file layout under unity/tools/ci/, script language (Python preferred), how the sample scene is built in Rust, the check scene's camera placement, PNG size.
- Whether the Console warning is checked once per domain reload or once per scene.

## 7 Builder check
Eight questions, all Minor (decided by the Manager and written into section 5): what the setup menu does with no URP asset, several quality levels or several renderers; which Unity version pins the test project; how many check pictures; which package version the shader job uses when the exact one is missing; whether a from-source 6000.0 leg blocks merges; whether CI compiles the test project's scripts; exactly when the water warning fires; which fix is the extra one. None needed Eden.
