# Unity water + look check (handoff notes, 2026-12-18 ~02:40 UTC)

**Finished later the same day.** Everything below "Left" was done and merged: the C# and shader
checks pass in CI for Unity 2022.3 and Unity 6 (the shader check preprocesses with DXC and
compiles with FXC /Gec against URP plus its universal-config package), the setup menu item,
unity/TestProject with its check menu, and the docs. What is left is opening the test project
in Unity. These notes are kept as the record of the earlier session.

Branch `unity-check` on Ajw2003/terraforge (pushed, 445b18a). Approved plan: docs/design/2026-12-18-unity-water-look-check-design.md (on the branch), research in docs/design/2026-12-18-unity-water-look-check-research.md. Eden approved the plan (01:58 thread, 02:04 main channel) and turned lean-rules off at 02:05.

## Why this session stopped
Lean-rules was loaded when this session started, so its hooks stay on here even after Eden turned it off: they block running any project code (python, cargo), many reads (sed, strings, gh logs piped), and lean-rules agents (stage gate stuck at "brainstorming awaits approval"; wrapped messages never count). cargo fmt/clippy/test can't run here, so a fresh session must finish. Also the git-guard rejects Claude co-author trailers and `cd x && ...` chains (use git -C).

## Done on the branch
- .github/workflows/unity-check.yml: job "C# (Unity X)" matrix 2022.3.76f1 / 6000.0.87f1, docker pulls unityci/editor:ubuntu-<v>-base-4.0.0, copies Managed, NetStandard, DotNetSdkRoslyn, NetCoreRuntime, MonoBleedingEdge/lib/mono/4.7.1-api, Resources/PackageManager/ProjectTemplates/libcache, runs unity/tools/ci/compile_csharp.py.
- First run (50207067310): Unity 6 leg: Runtime compiled OK in both player and editor variants against real Unity 6 + URP 17 DLLs (found in libcache/com.unity.template.2d-cross-platform-5.1.0). Editor variants failed only with CS1705: 4.7.1-api/Facades/netstandard.dll is 2.0 but UnityEngine modules need netstandard 2.1. FIX NEXT: use MonoBleedingEdge/lib/mono/unityjit-linux (+ Facades, whose netstandard should be 2.1) instead of 4.7.1-api for the editor profile (workflow docker cp path + script netfx_dir), or simply compile editor asmdefs against NetStandard 2.1 like runtime. Also drop "-noconfig" from the rsp (CS2023 warning). 2022.3 leg was still running.
- Fixes committed (not yet compiled by CI after the change):
  - TerraForgeWater.shader world_at: OpenGL remap lerp(UNITY_NEAR_CLIP_VALUE,1,z) when !UNITY_REVERSED_Z; header comment.
  - TerraForgeWater.cs: DestroyGenerated old mesh/material on rebuild; editor-only once-per-session warning (DepthProblem(): not URP / depth texture off / opaque off / default renderer copyDepthMode AfterTransparents), names the setup menu.
  - TerraForgeLookFeature.cs: old SetupRenderPasses/OnCameraSetup/Execute now compiled in Unity 6 too (#pragma warning disable CS0618, CS0672), SetupRenderPasses returns early unless RenderGraphSettings.enableRenderCompatibilityMode; pass.requiresIntermediateTexture = true under Unity 6.
  - TerraForgeLookLit.shader: forward pass tag now UniversalForwardOnly (URP deferred draws only that for shaders without GBuffer: UniversalRenderer.cs:272); new DepthNormalsOnly pass using URP Shaders/DepthNormalsPass.hlsl with _GBUFFER_NORMALS_OCT and _WRITE_RENDERING_LAYERS.
- Noticed, not in scope: TerraForge ground/plant shaders may also use UniversalForward and vanish in Deferred; check.

## Left (from the design, section 5)
1. Fix the editor profile in CI; get both C# legs green.
2. Editor/SetupUrp.cs: menu TerraForge > Set up URP for TerraForge (behaviour in design 5 + 7.1). URP 14 facts: UniversalRendererData.copyDepthMode public; asset m_RendererDataList / m_DefaultRendererIndex internal (use SerializedObject); add feature like ScriptableRendererDataEditor.AddComponent (CreateInstance, AddObjectToAsset, m_RendererFeatures + m_RendererFeatureMap with localId, ApplyModifiedProperties, SetDirty, Save). GraphicsSettings.defaultRenderPipeline; quality levels via SerializedObject on ProjectSettings/QualitySettings.asset m_QualitySettings[].customRenderPipeline.
3. Shader job (windows-latest, FXC) per design.
4. unity/TestProject + Rust test writing samples + check menu (7 PNGs + report.txt).
5. Docs (WATER.md, LOOKS.md, package README, README).
6. Rebase on main, cargo fmt --check, cargo clippy --workspace, cargo test --workspace, merge.
Extracted 2022.3 image files at /tmp/rs/u22 in the old container (not durable).
