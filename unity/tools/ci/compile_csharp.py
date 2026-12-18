#!/usr/bin/env python3
"""Compile the TerraForge Unity package's C# against a real Unity editor's assemblies.

No Unity process runs and no licence is needed: this uses Unity's own C# compiler (Roslyn, run
by the .NET runtime that ships inside the editor), Unity's engine and editor assemblies, and the
Unity-built package assemblies (URP, Core, Timeline, 2D Sprite) that the editor keeps for its
project templates. It catches wrong names, wrong types and API changes between Unity versions.

Usage (the CI workflow copies these folders out of a GameCI unityci/editor image first):

    compile_csharp.py --data <Editor/Data folder> --version 2022.3.76f1 [--package <dir>]
                      [--project-editor <dir> ...] [--out <dir>]

It compiles, in order:
  1. TerraForge.Companion (Runtime) as the player sees it (no UNITY_EDITOR, no editor assemblies)
  2. TerraForge.Companion (Runtime) as the editor sees it (UNITY_EDITOR)
  3. TerraForge.Companion.Editor without the 2D Sprite package
  4. TerraForge.Companion.Editor with it (TERRAFORGE_2D_SPRITE)
  5. each --project-editor folder (editor scripts of a test project), against 2 and 4
Exits 1 if any compile fails, 2 if the image lacks something this script needs.
"""

import argparse
import glob
import json
import os
import re
import subprocess
import sys

REQUIRED_PACKAGE_DLLS = [
    "Unity.RenderPipelines.Core.Runtime.dll",
    "Unity.RenderPipelines.Universal.Runtime.dll",
    "Unity.Timeline.dll",
]
SPRITE_DLL = "Unity.2D.Sprite.Editor.dll"


def fail_setup(msg):
    print(f"::error::{msg}")
    sys.exit(2)


def version_defines(version):
    """UNITY_x_y_OR_NEWER chain and the exact-version defines, as Unity sets them."""
    m = re.match(r"(\d+)\.(\d+)\.(\d+)", version)
    if not m:
        fail_setup(f"Cannot read the Unity version {version!r}")
    major, minor, patch = (int(g) for g in m.groups())
    chain = [(5, n) for n in range(3, 7)]
    for year in range(2017, 2024):
        last = {2017: 4, 2018: 4, 2019: 4, 2020: 3, 2021: 3, 2022: 3, 2023: 3}[year]
        chain += [(year, n) for n in range(1, last + 1)]
    chain += [(6000, n) for n in range(0, 10)]
    defines = []
    for y, n in chain:
        if (y, n) <= (major, minor):
            defines.append(f"UNITY_{y}_{n}_OR_NEWER")
    defines += [f"UNITY_{major}_{minor}_{patch}", f"UNITY_{major}_{minor}", f"UNITY_{major}"]
    return defines


COMMON_DEFINES = [
    "UNITY_STANDALONE_LINUX", "UNITY_STANDALONE", "PLATFORM_STANDALONE_LINUX",
    "PLATFORM_STANDALONE", "UNITY_64", "ENABLE_MONO", "ENABLE_PROFILER", "UNITY_ASSERTIONS",
    "CSHARP_7_3_OR_NEWER", "CSHARP_7_OR_LATER", "UNITY_INCLUDE_TESTS", "ENABLE_UNITYEVENTS",
    "ENABLE_VR", "ENABLE_PHYSICS", "ENABLE_TEXTURE_STREAMING", "ENABLE_CLOUD_SERVICES",
]
EDITOR_DEFINES = ["UNITY_EDITOR", "UNITY_EDITOR_64", "UNITY_EDITOR_LINUX"]
NETSTANDARD_DEFINES = ["NET_STANDARD_2_0", "NET_STANDARD_2_1", "NET_STANDARD", "NETSTANDARD",
                       "NETSTANDARD2_1"]
NETFX_DEFINES = ["NET_4_6", "NET_UNITY_4_8"]


def first_existing(data, patterns):
    """The first path under data that matches one of the glob patterns, or None."""
    for pattern in patterns:
        hits = sorted(glob.glob(os.path.join(data, pattern)))
        if hits:
            return hits[-1]
    return None


def dlls(folder):
    return sorted(glob.glob(os.path.join(folder, "*.dll")))


def find_package_dlls(data):
    """name -> path of the Unity-built package assemblies kept for the project templates."""
    found = {}
    root = os.path.join(data, "Resources", "PackageManager", "ProjectTemplates", "libcache")
    # URP templates first, so URP and its friends come from the same build.
    folders = sorted(glob.glob(os.path.join(root, "*", "ScriptAssemblies")),
                     key=lambda p: (0 if "universal" in p else 1, p))
    for folder in folders:
        for path in dlls(folder):
            found.setdefault(os.path.basename(path), path)
    return found


def asmdef_refs(folder):
    """The assembly names a folder's .asmdef references, or None when it has no .asmdef.

    Unity gives an asmdef only the package assemblies it names (engine and editor modules come
    with every assembly), so a missing reference fails here as it would in Unity. A folder with
    no .asmdef builds into Assembly-CSharp(-Editor), which sees every package assembly.
    """
    found = glob.glob(os.path.join(folder, "*.asmdef"))
    if not found:
        return None
    with open(found[0]) as f:
        refs = json.load(f).get("references", [])
    # GUID: references cannot be resolved here; name them in the asmdef instead.
    bad = [r for r in refs if r.startswith("GUID:")]
    if bad:
        fail_setup(f"{found[0]} references assemblies by GUID; use names so CI can check them.")
    return set(refs)


def only_referenced(paths, refs):
    if refs is None:
        return list(paths)
    return [p for p in paths if os.path.splitext(os.path.basename(p))[0] in refs]


def cs_files(folder):
    out = []
    for dirpath, dirnames, filenames in os.walk(folder):
        # Unity ignores folders ending in "~" and hidden ones.
        dirnames[:] = [d for d in dirnames if not d.endswith("~") and not d.startswith(".")]
        out += [os.path.join(dirpath, f) for f in filenames if f.endswith(".cs")]
    return sorted(out)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--data", required=True, help="the editor's Editor/Data folder")
    ap.add_argument("--version", required=True, help="Unity version, e.g. 2022.3.76f1")
    here = os.path.dirname(os.path.abspath(__file__))
    ap.add_argument("--package", default=os.path.join(here, "..", "..", "com.terraforge.companion"))
    ap.add_argument("--project-editor", action="append", default=[])
    ap.add_argument("--out", default="unity-csharp-out")
    args = ap.parse_args()

    data = os.path.abspath(args.data)
    package = os.path.abspath(args.package)
    out = os.path.abspath(args.out)
    os.makedirs(out, exist_ok=True)

    # Unity 6.3 and earlier ship Roslyn and a .NET runtime in their own folders; later Unity 6
    # versions ship a whole .NET SDK instead, with Roslyn inside it.
    dotnet = first_existing(data, ["NetCoreRuntime/dotnet", "DotNetSdk/dotnet"])
    csc = first_existing(data, ["DotNetSdkRoslyn/csc.dll", "DotNetSdk/sdk/*/Roslyn/bincore/csc.dll"])
    if not dotnet or not csc:
        fail_setup(f"No dotnet or csc.dll in {data}: " + ", ".join(sorted(os.listdir(data))))
    print(f"Compiler: {os.path.relpath(csc, data)} run by {os.path.relpath(dotnet, data)}")

    engine_dir = os.path.join(data, "Managed", "UnityEngine")
    engine_all = dlls(engine_dir)
    if not engine_all:
        fail_setup(f"No Unity assemblies in {engine_dir}")
    engine_player = [p for p in engine_all if not os.path.basename(p).startswith("UnityEditor")]

    netstandard = [os.path.join(data, "NetStandard", "ref", "2.1.0", "netstandard.dll")]
    netstandard += dlls(os.path.join(data, "NetStandard", "compat", "2.1.0", "shims", "netfx"))
    netfx_dir = first_existing(data, ["MonoBleedingEdge/lib/mono/4.7.1-api",
                                      "UnityReferenceAssemblies/unity-4.8-api"]) or ""
    # Unity references netstandard 2.1 for the .NET Framework profile too (the 4.7.1-api Facades
    # folder holds the 2.0 one, which Unity 6's engine modules are too new for), plus the shims
    # that forward netstandard 2.1 types to mscorlib. compile_one keeps the first of each name.
    netfx = [netstandard[0]]
    netfx += dlls(os.path.join(data, "NetStandard", "compat", "2.1.0", "shims", "netfx"))
    netfx += dlls(netfx_dir) + dlls(os.path.join(netfx_dir, "Facades"))
    if not os.path.exists(netstandard[0]) or not netfx:
        fail_setup("Missing the .NET reference assemblies in the image")

    pkg = find_package_dlls(data)
    missing = [d for d in REQUIRED_PACKAGE_DLLS if d not in pkg]
    if missing:
        fail_setup("This Unity image has no Unity-built " + ", ".join(missing)
                   + " in Resources/PackageManager/ProjectTemplates/libcache.")
    print("Package assemblies from the image:")
    for name in REQUIRED_PACKAGE_DLLS + [SPRITE_DLL]:
        print(f"  {name}: {pkg.get(name, 'not found')}")
    pkg_player = [p for n, p in pkg.items() if "Editor" not in n and "TestRunner" not in n]
    pkg_editor_all = list(pkg.values())
    pkg_editor_no_sprite = [p for n, p in pkg.items() if not n.startswith("Unity.2D.")]

    vdefs = version_defines(args.version)
    failures = []

    def compile_one(label, name, sources, refs, defines, netrefs):
        target = os.path.join(out, label, name + ".dll")
        os.makedirs(os.path.dirname(target), exist_ok=True)
        rsp = os.path.join(out, label, name + ".rsp")
        lines = [
            "-target:library", "-nostdlib+", "-deterministic", "-debug-",
            "-langversion:9.0", "-nologo", "-warn:4",
            # The same warnings Unity turns off for every project.
            "-nowarn:0169,0649,1701,1702",
            f"-out:{target}",
            "-define:" + ";".join(defines),
        ]
        seen = set()
        for r in netrefs + refs:
            base = os.path.basename(r)
            if base in seen:
                continue
            seen.add(base)
            lines.append(f'-r:"{r}"')
        lines += [f'"{s}"' for s in sources]
        with open(rsp, "w") as f:
            f.write("\n".join(lines) + "\n")
        print(f"\n=== {label}: {name} ({len(sources)} files) ===", flush=True)
        res = subprocess.run([dotnet, csc, f"@{rsp}"], capture_output=True, text=True)
        text = (res.stdout + res.stderr).strip()
        for line in text.splitlines():
            line = line.replace(package + os.sep, "")
            if ": error " in line:
                print(f"::error::{label}: {line}")
            elif ": warning " in line:
                print(f"::warning::{label}: {line}")
            else:
                print(line)
        if res.returncode != 0:
            failures.append(label)
            print(f"FAILED: {label}")
            return None
        print(f"OK: {label}")
        return target

    runtime_dir = os.path.join(package, "Runtime")
    editor_dir = os.path.join(package, "Editor")
    runtime_src = cs_files(runtime_dir)
    editor_src = cs_files(editor_dir)
    runtime_refs = asmdef_refs(runtime_dir)
    editor_refs = asmdef_refs(editor_dir)

    base_player = COMMON_DEFINES + NETSTANDARD_DEFINES + vdefs
    base_editor_rt = COMMON_DEFINES + NETSTANDARD_DEFINES + EDITOR_DEFINES + vdefs
    base_editor = COMMON_DEFINES + NETFX_DEFINES + EDITOR_DEFINES + vdefs

    compile_one("1-runtime-player", "TerraForge.Companion", runtime_src,
                engine_player + only_referenced(pkg_player, runtime_refs), base_player, netstandard)
    runtime_editor = compile_one("2-runtime-editor", "TerraForge.Companion", runtime_src,
                                 engine_all + only_referenced(pkg_editor_all, runtime_refs),
                                 base_editor_rt, netstandard)
    editor_sprite = None
    if runtime_editor:
        compile_one("3-editor-no-sprite", "TerraForge.Companion.Editor", editor_src,
                    [runtime_editor] + engine_all
                    + only_referenced(pkg_editor_no_sprite, editor_refs), base_editor, netfx)
        if SPRITE_DLL in pkg:
            editor_sprite = compile_one(
                "4-editor-sprite", "TerraForge.Companion.Editor", editor_src,
                [runtime_editor] + engine_all + only_referenced(pkg_editor_all, editor_refs),
                base_editor + ["TERRAFORGE_2D_SPRITE"], netfx)
        else:
            print(f"::warning::{SPRITE_DLL} is not in this image: skipped the 2D Sprite build.")
    for i, folder in enumerate(args.project_editor):
        if not (runtime_editor and editor_sprite):
            print("::error::Skipped the test project's editor scripts: the package failed.")
            failures.append(f"5-project-editor-{i}")
            break
        own = {"TerraForge.Companion": runtime_editor, "TerraForge.Companion.Editor": editor_sprite}
        refs = asmdef_refs(folder)
        mine = [p for n, p in own.items() if refs is None or n in refs]
        compile_one(f"5-project-editor-{i}", f"ProjectEditor{i}", cs_files(folder),
                    mine + engine_all + only_referenced(pkg_editor_all, refs), base_editor, netfx)

    if failures:
        print("\nFailed: " + ", ".join(failures))
        sys.exit(1)
    print("\nAll C# builds passed.")


if __name__ == "__main__":
    main()
