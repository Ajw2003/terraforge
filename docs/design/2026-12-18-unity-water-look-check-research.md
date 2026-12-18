# Research log: can the TerraForge Unity companion's water and look exports be checked without Unity, and what would break in real Unity?

Date: 2026-12-18. Researcher: Research agent (read and measure only; no project file, git or settings changed).

Where this log lives: the caller asked for this path (outside the repo) and said not to edit project files, so it is not under `docs/research/`.

## The question (from the brief, answered only inside these four parts)

1. Can a GitHub Actions Linux job compile the companion package's C# (Runtime and Editor asmdefs) against real Unity assemblies without a Unity licence (GameCI image, Unity's Roslyn, package sources)? Exact paths, how to find the newest tags, defines, asmdef handling, pitfalls, simpler routes.
2. Can the companion's shaders be meaningfully compile-checked against URP's real ShaderLibrary without Unity (DXC/FXC/glslang, extracted HLSLPROGRAM blocks, `Packages/...` include mapping, Unity's macros)? What does the repo already do?
3. Review Runtime/Water and Runtime/Look (C# and shaders) against real URP 14.0.x and 17.0.x; list what would fail to compile or misbehave; check the asmdef references.
4. Do the Rust exporters write field names and value types that `JsonUtility` reads into `WaterFile.cs` and `LookSettings.cs`?

## What was looked at, and how

- Repo: `/home/claude/terraforge`. The brief names branch `unity-check`, but it does not exist locally or on origin (`git branch -a` lists only `main` and `origin/main`). Everything below is from `main` at commit `61bd4ac`.
- Unity's Graphics repo (URP and Core RP source): sparse, shallow clones of `2022.3/staging` (commit `03ca85dffdde4b7bc1d6870074e6f5ff9f0352a3`, URP and Core 14.0.12) and `6000.0/staging` (commit `52dcb5726277b769559de8bf0155f7b021bea913`, URP and Core 17.0.4), made with `git clone --depth 1 --filter=blob:none --sparse`. The GitHub API answered 403 for other repos in this session, but plain git and raw.githubusercontent.com worked.
- GameCI editor image: read `game-ci/docker`'s Dockerfiles from raw.githubusercontent.com. Then downloaded the editor layer of `unityci/editor:ubuntu-2022.3.76f1-base-4.0.0` (layer `sha256:7d96e6f21d39…`, 4.45 GB, amd64) from registry-1.docker.io. It was streamed through `tar`, keeping a full file listing (51,984 entries) and pulling out only Managed, NetStandard, DotNetSdkRoslyn, NetCoreRuntime, MonoBleedingEdge/lib/mono, Resources/PackageManager and CGIncludes into `/tmp/rs/u22`.
- Ran no downloaded program. Auto mode blocked running the image's `dotnet` (an untrusted downloaded binary), so no real compile was tried here. DLL metadata was read with the Python `dnfile` library, installed into `/tmp/rs/py`.
- Docker Hub tag API (`hub.docker.com/v2/repositories/unityci/editor/tags/...`) for the newest tags.
- Unity manuals, URP package docs, Microsoft docs and Unity Discussions, through WebFetch and WebSearch.

## Findings

### 1. Compiling the companion's C# on a Linux Actions job without a licence

Short answer: yes. No Unity process has to run, so no licence is activated. The GameCI editor image already holds everything a compile needs, including **Unity-built DLLs for URP, Core RP, Timeline and 2D Sprite**. So for 2022.3 you do not even need to compile URP from source. (Checked for 2022.3.76f1. Not checked for 6000.0, see "Could not check".)

#### 1a. Where things are in the image (checked by listing the 2022.3.76f1 layer)

GameCI copies the editor to `$UNITY_PATH` = `/opt/unity`: `COPY --from=builder /opt/unity/editors/$version/ "$UNITY_PATH/"` (game-ci/docker `images/ubuntu/editor/Dockerfile` line 232; `ENV UNITY_PATH="/opt/unity"` in `images/ubuntu/base/Dockerfile` line 219). Source: https://raw.githubusercontent.com/game-ci/docker/main/images/ubuntu/editor/Dockerfile and https://raw.githubusercontent.com/game-ci/docker/main/images/ubuntu/base/Dockerfile

Under `/opt/unity/Editor/Data/` (all seen in the layer):

| What | Path | Notes (checked) |
|---|---|---|
| Unity engine modules + facades | `Managed/UnityEngine/UnityEngine.*Module.dll` (70 modules), `Managed/UnityEngine/UnityEditor.CoreModule.dll` and the other `UnityEditor.*Module.dll`, plus `Managed/UnityEngine/UnityEngine.dll` and `Managed/UnityEngine/UnityEditor.dll` | The `Managed/UnityEngine/UnityEngine.dll` holds 3,545 type forwarders. `UnityEditor.dll` in the same folder holds 5,972. Unity-built package DLLs reference the modules (e.g. `UnityEngine.CoreModule`, `UnityEditor.CoreModule`). |
| Monolithic legacy assemblies | `Managed/UnityEngine.dll` (4,073 types, refs only netstandard), `Managed/UnityEditor.dll` | **Do not mix with the module set** (duplicate types). |
| .NET Standard 2.1 refs | `NetStandard/ref/2.1.0/netstandard.dll`, `NetStandard/compat/2.1.0/shims/netfx/*.dll` and `shims/netstandard/*.dll` (103 files), `NetStandard/Extensions/2.0.0/` | |
| .NET Framework profile | `MonoBleedingEdge/lib/mono/4.7.1-api/` (+ `Facades/netstandard.dll`), `4.8-api/`, `unityjit-linux/` (+ `Facades/`, 143 facades), `unityaot-linux/` | |
| Roslyn | `DotNetSdkRoslyn/csc.dll` | Microsoft.CodeAnalysis.CSharp 4.3.1-3.22526.13 (`csc.deps.json`); README "Version used: 6.0.413" |
| .NET runtime for csc | `NetCoreRuntime/dotnet`, `NetCoreRuntime/shared/Microsoft.NETCore.App/6.0.21` | `csc.runtimeconfig.json` asks for 6.0.21 |
| Core package sources (exact editor version) | `Resources/PackageManager/BuiltInPackages/com.unity.render-pipelines.core`, `…universal`, `…universal-config`, `…shadergraph`, `com.unity.ugui`, `com.unity.2d.sprite`, `com.unity.modules.*` | URP/Core/ShaderGraph 14.0.12, universal-config 14.0.10, ugui 1.0.0, 2d.sprite 1.0.0 |
| Registry package tarballs | `Resources/PackageManager/Editor/*.tgz` | e.g. `com.unity.burst-1.8.29.tgz`, `com.unity.mathematics-1.2.6.tgz`, `com.unity.collections-1.2.4.tgz`, `com.unity.timeline-1.8.12.tgz`, `com.unity.searcher-4.9.2.tgz`, `com.unity.inputsystem-1.19.0.tgz`, `com.unity.adaptiveperformance-5.1.6.tgz` |
| **Unity-built package DLLs** | `Resources/PackageManager/ProjectTemplates/libcache/com.unity.template.universal-2d-2.1.3/ScriptAssemblies/` | 64 DLLs including `Unity.RenderPipelines.Core.Runtime.dll`, `Unity.RenderPipelines.Universal.Runtime.dll`, `Unity.RenderPipeline.Universal.ShaderLibrary.dll`, `Unity.RenderPipelines.Universal.Config.Runtime.dll`, `Unity.RenderPipelines.Universal.2D.Internal.dll`, `Unity.Timeline.dll`, `Unity.2D.Sprite.Editor.dll`, `UnityEngine.UI.dll`, `Unity.Mathematics.dll`, `Unity.Burst.dll`, `Unity.Collections.dll` |
| Source generators | `Tools/Unity.SourceGenerators/Unity.SourceGenerators.dll`, `Tools/Unity.SourceGenerators/Unity.Properties.SourceGenerator.dll` | |

The template's `ProjectData~/Packages/packages-lock.json` (inside `ProjectTemplates/com.unity.template.universal-2d-2.1.3.tgz`) pins URP/Core/ShaderGraph **14.0.11** (builtin), Timeline **1.7.6** (the companion's own pin), Burst 1.8.19, Mathematics 1.2.6, Collections 1.2.4 and 2d.sprite 1.0.0. So those DLLs are URP 14.0.11, close to but not exactly the editor's bundled 14.0.12 or the companion's 14.0.8.

The prebuilt runtime package DLLs reference `netstandard` (dnfile: `Unity.RenderPipelines.Universal.Runtime` refs `netstandard, UnityEngine.CoreModule, Unity.RenderPipelines.Core.Runtime, UnityEditor.CoreModule, …`). The editor-only `Unity.2D.Sprite.Editor.dll` refs `mscorlib, System, System.Core, UnityEngine.CoreModule, UnityEditor.CoreModule, …`. So **editor-only asmdefs compile against the .NET Framework profile, and other asmdefs against .NET Standard 2.1**. Supporting evidence:
- Unity issue title "NET_STANDARD_2_1, NET_STANDARD_2_0 are not defined when asmdef targets Editor only": https://issuetracker.unity.com/issues/12524 (only the title could be read)
- `EditorAssembliesCompatibilityLevel` "Default is equivalent to NET_Unity_4_8" (2023.1+): https://docs.unity3d.com/ja/2023.1/ScriptReference/EditorAssembliesCompatibilityLevel.html

The exact files Unity references for editor-only assemblies (`4.7.1-api` + `Facades`, or `unityjit-linux`) are from memory, not checked.

#### 1b. Newest tags and how to find them

- Tag pattern: `unityci/editor:ubuntu-<version>-base-<gameci version>`, e.g. `ubuntu-2022.3.76f1-base-4.0.0` (rolling aliases `-base-4` and `-base-4.0` also exist).
- The Docker Hub list API stops after 10 pages of 100 results, so paging `?name=ubuntu-2022.3.` never reaches the newest tags. Probe single tags instead: `GET https://hub.docker.com/v2/repositories/unityci/editor/tags/ubuntu-2022.3.<N>f1-base-4.0.0` (200 = exists).
- Result on 2026-12-18:
  - 2022.3: newest is **`ubuntu-2022.3.76f1-base-4.0.0`** (77–95 answered 404). `-base-4` alias digest `sha256:e98b98ed…`, full size 4,673,725,361 bytes, updated 2026-11-18.
  - 6000.0: newest is **`ubuntu-6000.0.87f1-base-4.0.0`** (88–95 answered 404; 59 was not offered among 46–70). Updated 2026-12-10, full size 4,940,147,326.
- Other channels I did not probe: `f2` and later suffixes, and other GameCI tag families such as `-linux-il2cpp-`.
- Docker Hub anonymous pull limit: the registry answered `ratelimit-limit: 100;w=3600`, and this sandbox hit `429 TOOMANYREQUESTS` after a handful of manifest calls. On Actions, log in to Docker Hub (or cache the extracted folders) so pulls are not throttled.

#### 1c. Defines Unity sets for an editor compile

A real Unity 2022.3.29f1 `Assembly-CSharp.csproj` (macOS editor, Standalone OSX target), read via https://huggingface.co/doc2txt/3DSurvivalGame/blob/main/Assembly-CSharp.csproj, has `LangVersion 9.0`, `TargetFramework netstandard2.1`, references `NetStandard/ref/2.1.0/netstandard.dll` and `NetStandard/compat/2.1.0/shims/...`, and defines:

`UNITY_2022_3_29 UNITY_2022_3 UNITY_2022 UNITY_5_3_OR_NEWER … UNITY_2022_3_OR_NEWER` (the full `_OR_NEWER` chain from 5_3 through 2022_3), `PLATFORM_ARCH_64 UNITY_64 UNITY_INCLUDE_TESTS ENABLE_AR ENABLE_AUDIO ENABLE_CACHING ENABLE_CLOTH ENABLE_MICROPHONE ENABLE_MULTIPLE_DISPLAYS ENABLE_PHYSICS ENABLE_TEXTURE_STREAMING ENABLE_VIRTUALTEXTURING ENABLE_LZMA ENABLE_UNITYEVENTS ENABLE_VR ENABLE_WEBCAM ENABLE_UNITYWEBREQUEST ENABLE_WWW ENABLE_CLOUD_SERVICES… ENABLE_DIRECTOR_AUDIO ENABLE_DIRECTOR_TEXTURE ENABLE_MANAGED_JOBS ENABLE_MANAGED_TRANSFORM_JOBS ENABLE_MANAGED_ANIMATION_JOBS ENABLE_MANAGED_AUDIO_JOBS ENABLE_MANAGED_UNITYTLS INCLUDE_DYNAMIC_GI ENABLE_SCRIPTING_GC_WBARRIERS PLATFORM_SUPPORTS_MONO RENDER_SOFTWARE_CURSOR ENABLE_VIDEO … PLATFORM_STANDALONE TEXTCORE_1_0_OR_NEWER PLATFORM_STANDALONE_OSX UNITY_STANDALONE_OSX UNITY_STANDALONE … ENABLE_MONO NET_STANDARD_2_0 NET_STANDARD NET_STANDARD_2_1 NETSTANDARD NETSTANDARD2_1 ENABLE_PROFILER DEBUG TRACE UNITY_ASSERTIONS UNITY_EDITOR UNITY_EDITOR_64 UNITY_EDITOR_OSX ENABLE_UNITY_COLLECTIONS_CHECKS ENABLE_BURST_AOT … ENABLE_LEGACY_INPUT_MANAGER TEXTCORE_FONT_ENGINE_1_5_OR_NEWER CSHARP_7_OR_LATER CSHARP_7_3_OR_NEWER`.

For Linux use `UNITY_EDITOR_LINUX` and `UNITY_STANDALONE_LINUX` / `PLATFORM_STANDALONE_LINUX`.

Documented symbol lists:
- 2022.3: https://docs.unity3d.com/cn/2022.3/Manual/PlatformDependentCompilation.html (UNITY_EDITOR, UNITY_EDITOR_WIN/OSX/LINUX, UNITY_X / UNITY_X_Y / UNITY_X_Y_Z / UNITY_X_Y_OR_NEWER, ENABLE_MONO, ENABLE_IL2CPP, NET_4_6, NET_STANDARD_2_0, NET_STANDARD_2_1, NET_STANDARD, NETSTANDARD2_1, NETSTANDARD, CSHARP_7_3_OR_NEWER, ENABLE_INPUT_SYSTEM, ENABLE_LEGACY_INPUT_MANAGER, UNITY_SERVER, DEVELOPMENT_BUILD and more)
- 6000.0: https://docs.unity.com/en-us/engine/6000.0/manual/programming-environment/script-compilation/conditional-compilation/scripting-symbol-reference (example `UNITY_6000`, `UNITY_6000_0`, `UNITY_6000_0_33`, `UNITY_6000_0_OR_NEWER`)

For Unity 6, the `_OR_NEWER` chain continuing through `UNITY_2023_x_OR_NEWER` to `UNITY_6000_0_OR_NEWER` is from memory, not checked.

Symbols that matter here:
- **The companion** uses only `UNITY_EDITOR` (3 places), `UNITY_6000_0_OR_NEWER` (3) and `TERRAFORGE_2D_SPRITE` (1). Checked with grep over `unity/`. Every `UnityEditor` use in Runtime is inside `#if UNITY_EDITOR`: `Runtime/Weather/TerraForgeWeather.cs:111`, `Runtime/Look/TerraForgeLook.cs:99-114`.
- **URP and Core source** (only if you build them from source) branch mostly on `UNITY_EDITOR`, `ENABLE_VR`, `ENABLE_XR_MODULE`, `DEVELOPMENT_BUILD`, `ENABLE_UNITY_COLLECTIONS_CHECKS`, `ENABLE_VR_MODULE`, `ENABLE_INPUT_SYSTEM(_PACKAGE)`, `VISUAL_EFFECT_GRAPH_0_0_1_OR_NEWER` and `ENABLE_BURST_1_0_0_OR_NEWER`. Counted with `grep -rhoE '^\s*#\s*(if|elif)'` over both clones.

#### 1d. asmdef / asmref / versionDefines / defineConstraints / precompiled DLLs

- **Prebuilt route (recommended for 2022.3):** compile only the companion's two asmdefs.
  - Runtime `TerraForge.Companion`: .NET Standard 2.1 refs + `Managed/UnityEngine/*.dll` modules (add `UnityEditor.CoreModule` etc. for the editor variant) + libcache `Unity.RenderPipelines.Core.Runtime.dll`, `Unity.RenderPipelines.Universal.Runtime.dll` and their dependencies (`Unity.Mathematics`, `Unity.Burst`, `Unity.Collections`, `UnityEngine.UI`, `Unity.RenderPipeline.Universal.ShaderLibrary`, `Unity.RenderPipelines.Universal.Config.Runtime`, `Unity.RenderPipelines.Universal.2D.Internal`). Build it twice: once with the editor define set, and once without `UNITY_EDITOR` and without UnityEditor references (what a player build sees).
  - Editor `TerraForge.Companion.Editor`: .NET Framework profile + modules + `TerraForge.Companion.dll` + `Unity.Timeline.dll` + `Unity.2D.Sprite.Editor.dll`. Build it with and without `TERRAFORGE_2D_SPRITE`, because `versionDefines` sets that symbol only when `com.unity.2d.sprite` is installed (`Editor/TerraForge.Companion.Editor.asmdef`).
  - Command shape: `/opt/unity/Editor/Data/NetCoreRuntime/dotnet /opt/unity/Editor/Data/DotNetSdkRoslyn/csc.dll -noconfig -nostdlib -target:library -langversion:9.0 -define:… -r:… -out:… @sources`. This exact invocation was not run here; see "Could not check".
- **Source route (exact versions, more work):** compile Core/URP from `BuiltInPackages/` and Burst/Mathematics/Collections from `Resources/PackageManager/Editor/*.tgz`.
  - **asmdef references are mostly GUIDs**, resolved through the referenced package's `*.asmdef.meta`. Resolved here:

    | GUID | Assembly |
    |---|---|
    | `df380645…` | Unity.RenderPipelines.Core.Runtime |
    | `ab67fb10…` | Unity.RenderPipeline.Universal.ShaderLibrary |
    | `86bc95e6…` | Unity.RenderPipelines.Universal.Config.Runtime |
    | `e870d468…` | Unity.RenderPipelines.Universal.2D.Internal |
    | `d04eb9c5…` | Unity.VisualEffectGraph.Runtime |
    | `69257879…` | Unity.RenderPipelines.Core.Runtime.Shared (17) |
    | `4fd6538c…` | Unity.RenderPipelines.GPUDriven.Runtime (17) |
    | `2665a8d1…` | Unity.Burst |
    | `d8b63aba…` | Unity.Mathematics |
    | `e0cd2684…` | Unity.Collections |
    | `75469ad4…` | Unity.InputSystem |
    | `7dbf3297…` | Unity.AdaptivePerformance |

    Several of these point at packages that are not installed; Unity treats them as soft references. A Unity staff member (HaraldNielsen, 2019) said a missing asmdef "will not give an error about the missing asmdef but try to compile anyway": https://discussions.unity.com/t/asmdef-questions/737228
  - **Nested asmdef folders belong to their own assembly**: e.g. `com.unity.render-pipelines.universal/Runtime/2D/InternalBridge/Unity.RenderPipelines.Universal.2D.Internal.asmdef` sits inside URP's `Runtime/`, so exclude it from the Universal.Runtime source glob. **asmrefs add folders**: `Editor/ShaderGUI/MaterialAssemblyReference/MaterialAssemblyReference.asmref`.
  - Also honour each asmdef's `versionDefines` (Core: ENABLE_VR_MODULE, ENABLE_XR_MODULE, ENABLE_INPUT_SYSTEM_PACKAGE, …; URP: ENABLE_BURST_1_0_0_OR_NEWER, USING_ANIMATION_MODULE, USING_PHYSICS2D_MODULE, …), `includePlatforms`, `defineConstraints`, `allowUnsafeCode: true` (Core and URP), `noEngineReferences`, and `precompiledReferences` / `overrideReferences`. A dependency's precompiled DLLs come along (e.g. Burst's `Unity.Burst.Unsafe.dll`; from memory, not checked).
- **InternalsVisibleTo**: `UnityEngine.CoreModule` grants internals to, among others, `Unity.RenderPipelines.Universal.2D.Internal`, `Unity.RenderPipelines.GPUDriven.Runtime`, `Unity.Burst`, `Unity.Burst.Editor`, `Unity.Collections`, `Unity.Timeline`, `Unity.Timeline.Editor` and `Unity.2D.Sprite.Editor` (read from the custom-attribute blobs in `Managed/UnityEngine/UnityEngine.CoreModule.dll`). Assemblies built from source must keep these exact names, unsigned, or they lose access to engine internals.
- **ILPostProcessors** (`Unity.Burst.CodeGen`, `Unity.Collections.BurstCompatibilityGen` are in the libcache) only rewrite IL after the compile, so a compile check can skip them. **Source generators** in `Tools/Unity.SourceGenerators/` are passed by Unity as analyzers. The companion uses nothing that needs them. Whether Core/URP 17 source needs them was not checked.

#### 1e. Simpler routes

- **Easiest: the libcache DLLs.** Copy `ProjectTemplates/libcache/com.unity.template.universal-2d-2.1.3/ScriptAssemblies/*.dll` and `Managed/UnityEngine/*.dll` out of the image (for example `docker create` + `docker cp`), then run Unity's own csc. You do not compile URP at all.
- **Version caveat for the package's pins:** Unity docs say "Core packages are fixed to a single version matching the Editor version" (https://docs.unity3d.com/2022.3/Documentation/Manual/com.unity.render-pipelines.core.html). The URP 14 docs say "Since the release of Unity 2021.1, graphics packages are core Unity packages" (https://docs.unity3d.com/Packages/com.unity.render-pipelines.universal@14.0/manual/requirements.html). So the companion's `"com.unity.render-pipelines.universal": "14.0.8"` in `package.json` will in practice give users the editor's bundled URP (14.0.12 in 2022.3.76f1, 17.0.x in Unity 6).
- **needle-mirror** (GitHub mirrors of Unity packages) is not a usable fallback for current versions. `git ls-remote` shows `com.unity.burst` tags ending at 1.6.0-pre.2 and URP tags at 13.0.0-era.
- No existing open-source action that compiles Unity packages without a licence was found. GameCI's builder and test runner run the editor and need a licence.

### 2. Shader compile checks without Unity

What Unity itself does (2022.3): "Platforms that use DirectX use Microsoft's FXC HLSL compiler." OpenGL, Metal and Vulkan also go through FXC, followed by HLSLcc bytecode translation (https://docs.unity3d.com/2022.3/Documentation/Manual/shader-compilation.html). So **FXC (`vs_4_0`/`ps_4_0` or `_5_0`) with `SHADER_API_D3D11` is the closest offline check.** DXC (`-spirv` or DXIL) is stricter in places and is not what 2022.3 uses by default. glslang's HLSL reader is the weakest of the three.

What a meaningful check needs (sources: the code itself and Unity docs):
- **Extract** each Pass's `HLSLPROGRAM … ENDHLSL` plus every `HLSLINCLUDE` block in the file. "Unity includes this code in all shader programs that are defined in HLSLPROGRAM blocks, anywhere in this source file" (https://docs.unity3d.com/2022.3/Documentation/Manual/shader-shaderlab-code-blocks.html). Unlike CGPROGRAM, HLSLPROGRAM auto-includes nothing (same page).
- **Entry points** come from `#pragma vertex` / `#pragma fragment`. **Variants** come from `#pragma multi_compile*` lines: LookLit has `multi_compile_instancing` and `multi_compile_vertex _ _CASTING_PUNCTUAL_LIGHT_SHADOW`, so compile one file per stage per variant. FXC warns on Unity's own `#pragma` lines; strip them, or do not use `-WX`.
- **Include mapping**: make a folder `Packages/` with links `com.unity.render-pipelines.core` and `com.unity.render-pipelines.universal` pointing at the image's `BuiltInPackages/…` (exact editor version) or a Graphics clone, plus `com.terraforge.companion` pointing at `unity/com.terraforge.companion`. Pass its parent with `-I`. Relative includes such as `#include "TerraForgeStylise.hlsl"` resolve next to the including file.
- **Macros Unity sets** (https://docs.unity3d.com/2022.3/Documentation/Manual/SL-BuiltinMacros.html):
  - one `SHADER_API_*` (D3D11, GLCORE, GLES3, METAL, VULKAN) plus `SHADER_API_DESKTOP` or `SHADER_API_MOBILE`
  - `SHADER_TARGET` (e.g. 25 default, 45)
  - `UNITY_VERSION` ("202030 for Unity 2020.3.0", so e.g. 202237 for 2022.3.7)
  - one `SHADER_STAGE_VERTEX` / `SHADER_STAGE_FRAGMENT` per stage
  - `UNITY_COMPILER_HLSL`
  - the active keywords (e.g. `INSTANCING_ON`)
  - **Core RP defines `UNITY_REVERSED_Z`, `UNITY_UV_STARTS_AT_TOP` and `UNITY_NEAR_CLIP_VALUE` itself from `SHADER_API_*`** (`com.unity.render-pipelines.core/ShaderLibrary/API/D3D11.hlsl:3-5`, `Vulkan.hlsl:4-6`, chosen in `Common.hlsl:214-238`), so do not define them by hand.
- FXC is Windows-only (Windows SDK; https://learn.microsoft.com/en-ca/Windows/win32/direct3dtools/fxc). Whether `windows-latest` runners ship `fxc.exe` is from memory, not checked. On Linux, DXC exists as the Ubuntu package `dxc` (archive.ubuntu.com `pool/universe/d/directxshadercompiler/dxc_1.9.2602+dfsg-0ubuntu1_amd64.deb`, which is a newer release than the sandbox's 24.04; not installed or run here).

What the repo does now:
- `crates/tf_look/src/lib.rs:180-246` `unity_look_hlsl_compiles_with_glslang`:
  - Pastes `TerraForgeWeather.hlsl`, `TerraForgeLook.hlsl` and `TerraForgeLookPass.hlsl` into one file with **hand-written stubs** (`float4 _WorldSpaceCameraPos`, `Texture2D _Color/_Depth`, stub `tf_look_load_*`).
  - Compiles a fake `main` with `glslangValidator -D -S frag -e main -V`.
  - Skips silently when glslang is not installed (line 189).
  - **It does not include any URP or Core header and does not compile the `.shader` files** (TerraForgeLookPass.shader, TerraForgeLookLit.shader).
- `crates/tf_material/src/tests.rs:306-389` `unity_surface_function_compiles_with_glslang`: the same idea for generated material surface functions, with stubbed `TEXTURE2D`, `SAMPLER`, `SAMPLE_TEXTURE2D`, `_Time` and `UnpackNormalScale`.
- **No test touches `Runtime/Water/Shaders/TerraForgeWater.shader`** (grep for glslang/dxc/shader names in `crates`).
- The only workflow is `.github/workflows/windows-release.yml`; nothing installs glslang, so in CI these tests are skipped.

### 3. Review against real URP 14.0.x and 17.0.x

C# APIs checked and found present with matching signatures (so no compile error expected):

- **URP 14** (2022.3/staging):
  - `ScriptableRendererFeature.Create/AddRenderPasses(ref RenderingData)/SetupRenderPasses(in RenderingData)/Dispose(bool)` (`Runtime/ScriptableRendererFeature.cs:23,37,44,103`)
  - `ScriptableRenderer.cameraColorTargetHandle` (`Runtime/ScriptableRenderer.cs:417`)
  - `RenderingUtils.ReAllocateIfNeeded(ref RTHandle, in RenderTextureDescriptor, …, string name)` (`Runtime/RenderingUtils.cs:596`; the other overloads take a Vector2 or ScaleFunc second parameter, so there is no ambiguity)
  - `ConfigureInput`, `ConfigureTarget(RTHandle)`, `OnCameraSetup`, abstract `Execute` (`Runtime/Passes/ScriptableRenderPass.cs:376,579,631,675`)
  - `Blitter.BlitCameraTexture(cmd, src, dst)` and `(cmd, src, dst, Material, int)` (Core `Runtime/Utilities/Blitter.cs:342,377`)
- **URP 17** (6000.0/staging):
  - `Execute` is now `virtual`, not abstract (`Runtime/Passes/ScriptableRenderPass.cs:716`), so leaving it out under `UNITY_6000_0_OR_NEWER` compiles.
  - `RecordRenderGraph(RenderGraph, ContextContainer)` (`:722`)
  - `UniversalResourceData.activeColorTexture`, `isActiveTargetBackBuffer`, `cameraColor { get; set; }` (public setter), `cameraDepthTexture` (`Runtime/FrameData/UniversalResourceData.cs:20,71,113-116,180`)
  - `RenderGraph.GetTextureDesc`, `CreateTexture(in TextureDesc)`, `AddRasterRenderPass<PassData>(string, out PassData)` (Core `Runtime/RenderGraph/RenderGraph.cs:770,682,959`)
  - `UseTexture(in TextureHandle, AccessFlags = Read)`, `UseAllGlobalTextures(bool)`, `SetRenderAttachment(TextureHandle, int, AccessFlags = Write)`, `SetRenderFunc<PassData>(BaseRenderFunc<PassData, RasterGraphContext>)` (`IRenderGraphBuilder.cs:17,39,194,340`)
  - `TextureDesc.name/clearBuffer` (`RenderGraphResourceTexture.cs:204,219`)
  - `Blitter.BlitTexture(RasterCommandBuffer, RTHandle, Vector4, Material, int)` (`Utilities/Blitter.cs:475`). A `TextureHandle` argument picks this over the `RenderTargetIdentifier` overload at `:503`, because RTHandle converts implicitly to RenderTargetIdentifier but not back (`Textures/RTHandle.cs:148`), which makes RTHandle the better conversion target.
  - `RenderingData.cameraData` and `CameraData.cameraType` are not obsolete (`UniversalRenderPipelineCore.cs:127,372`).
  - The namespace `UnityEngine.Rendering.RenderGraphModule` lives in Core RP 17.
- **Shader library names used, present in both versions:**
  - URP: `SampleSceneDepth`, `LoadSceneDepth(uint2)`, `SampleSceneColor` (`ShaderLibrary/DeclareDepthTexture.hlsl`, `DeclareOpaqueTexture.hlsl`), `_ScaledScreenParams`, `UNITY_MATRIX_I_VP` (`ShaderLibrary/Input.hlsl:92,196` in 14 and `:108,216` in 17), `ApplyShadowBias` (`ShaderLibrary/Shadows.hlsl:472` in 14 and `:526` in 17)
  - Core: `ComputeWorldSpacePosition`, `LinearEyeDepth` (Core `ShaderLibrary/Common.hlsl:1327,1158`), `Blit.hlsl` with `TEXTURE2D_X(_BlitTexture)` and `Vert` (Core `Runtime/Utilities/Blit.hlsl` in both)
  - `_LightDirection` / `_LightPosition` are **not** declared in URP's ShaderLibrary, so LookLit's own declarations (`TerraForgeLookLit.shader:113-114`) do not clash.
  - No URP or Core header declares the TerraForge global names (`time`, `fog`, `wind`, `clouds`, `precip`, `sun_dir`, `light_dir`, `light_color`, `sky_*`, `fog_color`, `Surface`, `Rings`, `hash1x`, `value_noise`, `fbm`). The only `frag` is in `ObjectMotionVectors.hlsl`, which is not included (grep over both clones).
- **asmdef names resolve:**
  - Runtime refs `Unity.RenderPipelines.Core.Runtime` and `Unity.RenderPipelines.Universal.Runtime` match the real names on both branches.
  - Editor refs `TerraForge.Companion`, `Unity.Timeline` (Timeline 1.8.12 tgz has `Unity.Timeline` and `Unity.Timeline.Editor`) and `Unity.2D.Sprite.Editor` (BuiltInPackages `com.unity.2d.sprite/Editor/Unity.2D.Sprite.Editor.asmdef`) all exist.
  - `Runtime/Timeline` uses only `UnityEngine.Playables` (an engine module), so the Runtime asmdef needs no Timeline reference.
  - Editor code reaches URP only by reflection and shader names (`Editor/SceneImporter.cs:446,472`).
- **JsonUtility in field initializers is fine:** `JsonUtility.FromJsonInternal` carries `[ThreadSafe]` (read with dnfile from `UnityEngine.JSONSerializeModule.dll`), and the docs say "`FromJson` can be called from background threads" (https://docs.unity3d.com/cn/6000.0/ScriptReference/JsonUtility.FromJson.html). So `TerraForgeLook.cs:20,58` (`LookPresets.Settings` → `FromJsonOverwrite`) should not hit the "not allowed to be called from a MonoBehaviour constructor" error.

Things that would fail or misbehave in real Unity, most serious first:

1. **Water sees no scene depth in the Game view on new URP renderers (both 14 and 17).**
   - New `UniversalRendererData` assets default to `m_CopyDepthMode = CopyDepthMode.AfterTransparents` (URP 14 `Runtime/UniversalRendererData.cs:182`; URP 17 `:141`). Only assets from before that version keep AfterOpaques (14 `:356-361`).
   - With AfterTransparents, the depth copy runs at `AfterRenderingTransparents` unless a render pass asked for depth earlier through `ConfigureInput` (14 `Runtime/UniversalRenderer.cs:711-727`).
   - TerraForgeWater draws in the transparent queue (`TerraForgeWater.shader:31`, `Queue = Transparent-10`) and samples `_CameraDepthTexture` (`:281,289`) before that copy.
   - The Scene view always uses a depth prepass (`UniversalRenderer.cs:688`), so the water will look right in the Scene view and wrong in the Game view.
   - The README's "turn on Depth Texture and Opaque Texture" (`unity/com.terraforge.companion/README.md:19`) is not enough. It also needs Depth Texture Mode = After Opaques (or Force Prepass), or a tiny renderer pass calling `ConfigureInput(Depth)` before transparents.
   - URP docs for the setting: https://docs.unity3d.com/Packages/com.unity.render-pipelines.universal@14.0/manual/urp-universal-renderer.html
2. **TerraForge Look does nothing in Unity 6 projects upgraded from 2022.3 (Compatibility Mode).**
   - URP 17 migrates old global settings with `asset.m_EnableRenderGraph = false` (`Runtime/UniversalRenderPipelineGlobalSettings.cs:102-107`), and that becomes `enableRenderCompatibilityMode = !m_EnableRenderGraph` (`:204`).
   - In that mode URP calls `Execute`. Under `UNITY_6000_0_OR_NEWER` the feature has no `Execute` and no `SetupRenderPasses` (`TerraForgeLookFeature.cs:46-51,64-96`), so the base method logs "Execute is not implemented, the pass … won't be executed" every frame (`ScriptableRenderPass.cs:716-719`).
   - README line 146 claims URP 17 support with no caveat.
3. **Look Lit objects vanish from the depth texture when URP renders a DepthNormals prepass (SSAO, decals, deferred), so they get no outlines.**
   - When normals are needed, URP draws the prepass with `DepthNormals` / `DepthNormalsOnly` tags (`Runtime/Passes/DepthNormalOnlyPass.cs:22`, `UniversalRenderer.cs:1012-1041`; prepass forced when `requiresNormalsTexture`, `:692`).
   - `TerraForgeLookLit.shader` has only ForwardLit, ShadowCaster and DepthOnly passes (`:30,99,149`).
4. **Water world-position reconstruction is wrong on OpenGL (GLCore/GLES).**
   - URP's own recipe remaps depth with `lerp(UNITY_NEAR_CLIP_VALUE, 1, SampleSceneDepth(UV))` when `UNITY_REVERSED_Z` is off (https://docs.unity3d.com/Packages/com.unity.render-pipelines.universal@14.0/manual/writing-shaders-urp-reconstruct-world-position.html).
   - `world_at` passes raw depth (`TerraForgeWater.shader:251-254`). D3D, Vulkan and Metal are fine.
5. **Look pass shows black on GLES2:** Core 14's `GLES2.hlsl:162` defines `LOAD_TEXTURE2D` as `half4(0,0,0,0)`, and the pass reads colour with `LOAD_TEXTURE2D_X` (`TerraForgeLookPass.shader:31`). Only matters if a project still targets GLES2.
6. **Water and Look Lit are unlit without TerraForgeWeather.** Both read only TerraForge globals (`light_color`, `sky_*`, `fog_*`, `time`; `TerraForgeWeather.hlsl:13-34`). Those are set only by `TerraForgeWeather.Apply` (`Runtime/Weather/TerraForgeWeather.cs:123`), so with no TerraForgeWeather in the scene the water is dark and static. The docs do say to add it (`docs/WATER.md:128`).
7. **Lower-risk notes:**
   - The Unity 6 pass does not set `requiresIntermediateTexture`. If a user sets the renderer's Intermediate Texture to Auto, `activeColorTexture` may be the backbuffer and the pass returns early (`TerraForgeLookFeature.cs:74`). With the default Always and any active feature, URP makes one (`UniversalRendererData.cs:150`, `UniversalRendererRenderGraph.cs:318-319`).
   - `TerraForgeWater.LoadJson` `DestroyImmediate`s the child objects but not their `new Mesh`/`new Material` (`TerraForgeWater.cs:60,69,102`). Each rebuild leaks the old ones in the editor, and these unsaved objects get embedded in the scene file.
   - `MaterialPropertyBlock` use (`TerraForgeWaterBody.cs:166-182`) makes water renderers fall out of the SRP Batcher. That costs speed only, not correctness.
   - `Shader.Find("Hidden/TerraForge/Look")` in `Create` (`TerraForgeLookFeature.cs:29`) relies on the serialized field being saved, or on Always Included Shaders, for player builds. The README already says to add the shaders there.

Shader compile errors: none found by reading. **No shader was actually compiled** (see "Could not check"), so this is not proof.

### 4. Rust exporters vs JsonUtility

- `water.json` (`crates/tf_water/src/export.rs:35-54`):
  - Root keys `format` (string), `version` (u32), `axes` (string), `bodies` (array).
  - Body keys `id` (u64, `body.rs:16`), `name`, `kind` ("lake"/"river"), `level` (f32), `look` (serde of `WaterLook`), `mesh` {`positions`, `flow`, `depth` (flat f32 arrays), `indices` (u32 array)}.
  - These match `WaterFile.cs:14-17,39-46,56-62` exactly: `string`, `int`, `long`, `float`, `float[]`, `int[]` and nested `[Serializable]` classes.
- `WaterLook` (`crates/tf_water/src/look.rs:28-66`, `#[serde(default)]`, no renames):
  - The 18 fields match `WaterFile.cs:70-95` name for name (compared by script).
  - `style` serializes as `"realistic"` / `"ink"` (`rename_all = "snake_case"`, `look.rs:5`), which is what `IsInk` compares (`WaterFile.cs:97`).
  - `ink_tones` is u32 → `int`.
- `look.json` (`crates/tf_look/src/lib.rs:52-60`): `serde_json::to_value(LookSettings)` plus extra keys `format`, `version`, `name`.
  - The 21 fields of `LookSettings` (`crates/tf_look/src/settings.rs:10-55`, `#[serde(default)]`, no renames) match the 21 fields of `LookSettings.cs:16-55` (compared by script). Types line up: bool, u32 → int, f32 → float, [f32;3] → float[].
  - JsonUtility ignores the extra keys. `FromJsonOverwrite` keeps C# defaults for anything missing (`LookSettings.cs:68-73`; docs: "Any fields missing from the JSON keep their values as assigned by the constructor or field initializers").
- Mesh winding: TerraForge writes "counter-clockwise seen from above" (`crates/tf_water/src/mesh.rs:22-23`). Unity = (-x, y, z) turns the top view by 180°, which keeps CCW, while Unity's front faces are clockwise. So the flip in `TerraForgeWater.cs:95-101` is needed and correct for `Cull Back`.
- Edge cases (not seen in practice):
  - `json!` writes non-finite f32 as `null`. JsonUtility reading `null` into a float element was not checked.
  - A u64 id above `long.MaxValue` would not fit `long`.
  - JsonUtility support for `long` fields is from memory (the 2022.3 serialization page lists only "int, float, double, bool, string, etc.": https://docs.unity3d.com/2022.3/Documentation/Manual/script-Serialization.html).

## Could not check, and why

- **No real C# compile was run.** Auto mode blocked running the image's `NetCoreRuntime/dotnet` (a downloaded binary needs the user's yes). Everything in part 1 is file layout and metadata, not a compile result.
- **No shader was compiled.** Running a downloaded DXC or FXC needs the same yes, and glslang is not installed.
- **The Unity 6 image (6000.0.87f1) was not opened.** Docker Hub answered `429 TOOMANYREQUESTS` (`ratelimit-limit: 100;w=3600`, remaining 0) for over an hour. Not checked for 6000.0: whether it ships a template libcache with URP 17 DLLs, its Roslyn and .NET versions, and the Unity 6 define chain.
- The branch `unity-check` does not exist; `main` was reviewed.
- Exact URP 14.0.8 source was not compared. The review used 14.0.12 (staging and bundled) and the libcache's 14.0.11. The APIs used are long-standing.
- Whether GitHub's `windows-latest` image ships `fxc.exe`, and Unity's licence terms for using editor files outside the editor, were not checked.

## Open questions (lettered options; one suggested)

Q1. Which compile route should the CI job use?
- A. Prebuilt DLLs from the GameCI image's `ProjectTemplates/libcache/.../ScriptAssemblies` plus Unity's csc, for 2022.3. Add 6000.0 once its image is checked for the same folder. (suggested)
- B. Compile Core/URP/Burst/Mathematics/Collections from the image's `BuiltInPackages` and `*.tgz` sources: exact versions, but GUID refs, nested asmdefs, versionDefines and IVT names all have to be handled.
- C. Stay with the current stand-in and rely on a person opening Unity.

Q2. Which shader check?
- A. FXC on a Windows runner with `SHADER_API_D3D11`, the real URP ShaderLibrary from the image, every `.shader` pass and keyword variant. This matches Unity 2022.3's own compiler. (suggested)
- B. DXC on Linux (`-spirv` or DXIL) with the same setup: easy to run, but stricter than Unity's FXC path.
- C. Keep the glslang stub tests only, which never include URP headers and skip the water shader.

Q3. How to handle the water depth problem (finding 3.1)?
- A. Have the package make sure depth is copied before transparents, e.g. a small renderer pass that calls `ConfigureInput(ScriptableRenderPassInput.Depth)` at `BeforeRenderingTransparents`, and say so in the README. (suggested)
- B. Only document "set Depth Texture Mode to After Opaques" in the README and the import check.

Q4. Unity 6 Compatibility Mode (finding 3.2)?
- A. Keep a URP 14-style `Execute`/`SetupRenderPasses` path compiled in under Unity 6 too, used when render graph is off. (suggested)
- B. Document that the look needs render graph on (Project Settings > Graphics > URP, Compatibility Mode off).

## Sources

- Repo files as cited (`path:line`), from `main` @ `61bd4ac`.
- Unity Graphics: https://github.com/Unity-Technologies/Graphics (branches `2022.3/staging` @ `03ca85dffdde4b7bc1d6870074e6f5ff9f0352a3`, `6000.0/staging` @ `52dcb5726277b769559de8bf0155f7b021bea913`; paths as cited).
- GameCI Dockerfiles: https://raw.githubusercontent.com/game-ci/docker/main/images/ubuntu/editor/Dockerfile, https://raw.githubusercontent.com/game-ci/docker/main/images/ubuntu/base/Dockerfile
- Docker Hub: https://hub.docker.com/r/unityci/editor/tags (API probes as described); registry-1.docker.io manifests and blob `sha256:7d96e6f21d399c69084a082bf6e27f481b7b81caadcab24024ae966d4e1a5532`.
- Unity docs:
  - https://docs.unity3d.com/cn/2022.3/Manual/PlatformDependentCompilation.html
  - https://docs.unity.com/en-us/engine/6000.0/manual/programming-environment/script-compilation/conditional-compilation/scripting-symbol-reference
  - https://docs.unity3d.com/2022.3/Documentation/Manual/shader-compilation.html
  - https://docs.unity3d.com/2022.3/Documentation/Manual/SL-BuiltinMacros.html
  - https://docs.unity3d.com/2022.3/Documentation/Manual/shader-shaderlab-code-blocks.html
  - https://docs.unity3d.com/Packages/com.unity.render-pipelines.universal@14.0/manual/urp-universal-renderer.html
  - https://docs.unity3d.com/Packages/com.unity.render-pipelines.universal@14.0/manual/writing-shaders-urp-reconstruct-world-position.html
  - https://docs.unity3d.com/Packages/com.unity.render-pipelines.universal@14.0/manual/requirements.html
  - https://docs.unity3d.com/2022.3/Documentation/Manual/com.unity.render-pipelines.core.html
  - https://docs.unity3d.com/cn/6000.0/ScriptReference/JsonUtility.FromJson.html
  - https://docs.unity3d.com/2022.3/Documentation/Manual/script-Serialization.html
  - https://docs-alpha.unity3d.com/Manual/script-serialization-errors.html
  - https://docs.unity3d.com/ja/2023.1/ScriptReference/EditorAssembliesCompatibilityLevel.html
- Unity issue tracker: https://issuetracker.unity.com/issues/12524
- Unity Discussions: https://discussions.unity.com/t/asmdef-questions/737228
- Real Unity csproj: https://huggingface.co/doc2txt/3DSurvivalGame/blob/main/Assembly-CSharp.csproj
- Microsoft FXC: https://learn.microsoft.com/en-ca/Windows/win32/direct3dtools/fxc
