#!/usr/bin/env python3
"""Compile the TerraForge Unity package's shaders against URP's real shader library with FXC.

Unity compiles shaders for Direct3D 11 with Microsoft's FXC. This does the same outside Unity: it
takes each HLSLPROGRAM pass from each .shader in the package (with the HLSLINCLUDE blocks Unity
adds to it), sets the macros Unity sets, and compiles its vertex and fragment programs with FXC
against URP's own ShaderLibrary. It catches wrong names, wrong types and URP header changes
between URP versions. It runs on Windows, where FXC is.

Usage:

    compile_shaders.py --unity 2022.3.76f1 --urp-version 14.0.12 [--fxc fxc.exe]
                       [--package <dir>] [--work <dir>]

downloads URP and Core at that version from Unity's package registry (or, if it is missing, the
newest with the same major.minor, and says so). --urp <folder> --core <folder> use local copies
instead, for example the ones inside a Unity editor's Data/Resources/PackageManager/BuiltInPackages.

Each pass is compiled with its default keywords, then with each keyword from its multi_compile
and shader_feature lines on its own. Exits 1 if any compile fails, 2 on a setup problem.
"""

import argparse
import glob
import json
import os
import re
import shutil
import subprocess
import sys
import tarfile
import urllib.request

REGISTRY = "https://packages.unity.com"

INCLUDE_EXTS = (".hlsl", ".hlslinc", ".cginc", ".h", ".cg", ".glslinc")

# What Unity defines for a Direct3D 11 desktop compile (Unity manual, "Built-in shader macros"),
# plus the graphics-tier defines it sets on desktop.
UNITY_DEFINES = [
    "SHADER_API_D3D11", "SHADER_API_DESKTOP", "UNITY_COMPILER_HLSL",
    "UNITY_ENABLE_REFLECTION_BUFFERS", "UNITY_USE_DITHER_MASK_FOR_ALPHABLENDED_SHADOWS",
    "UNITY_PBS_USE_BRDF1", "UNITY_SPECCUBE_BOX_PROJECTION", "UNITY_SPECCUBE_BLENDING",
    "UNITY_ENABLE_DETAIL_NORMALMAP", "UNITY_LIGHT_PROBE_PROXY_VOLUME",
    "UNITY_LIGHTMAP_FULL_HDR", "UNITY_ENABLE_NATIVE_SHADOW_LOOKUPS",
]

BUILTIN_SETS = {
    "multi_compile_instancing": ["_", "INSTANCING_ON"],
    "multi_compile_fog": ["_", "FOG_LINEAR", "FOG_EXP", "FOG_EXP2"],
}


def fail_setup(msg):
    print(f"::error::{msg}")
    sys.exit(2)


def unity_version_number(version):
    """UNITY_VERSION as Unity sets it: 2021.2 is 202120, 6000.0.x is 60000x (patch capped at 9)."""
    m = re.match(r"(\d+)\.(\d+)\.(\d+)", version)
    if not m:
        fail_setup(f"Cannot read the Unity version {version!r}")
    major, minor, patch = (int(g) for g in m.groups())
    return major * 100 + minor * 10 + min(patch, 9)


def strip_comments(text):
    """Remove // and /* */ comments, keeping line breaks so line numbers stay right."""
    out, i, n = [], 0, len(text)
    while i < n:
        if text.startswith("//", i):
            j = text.find("\n", i)
            i = n if j < 0 else j
        elif text.startswith("/*", i):
            j = text.find("*/", i + 2)
            j = n if j < 0 else j + 2
            out.append("\n" * text.count("\n", i, j))
            i = j
        elif text[i] == '"':
            j = i + 1
            while j < n and text[j] != '"':
                j += 2 if text[j] == "\\" else 1
            out.append(text[i:j + 1])
            i = j + 1
        else:
            out.append(text[i])
            i += 1
    return "".join(out)


def parse_shader(path):
    """The shader's name and its passes: (pass label, HLSL source, first line of the program)."""
    raw = open(path, encoding="utf-8").read()
    text = strip_comments(raw)
    name_m = re.search(r'Shader\s+"([^"]+)"', text)
    shader_name = name_m.group(1) if name_m else os.path.basename(path)
    token = re.compile(r"\b(SubShader|Pass|HLSLINCLUDE|HLSLPROGRAM|CGPROGRAM|CGINCLUDE|ENDHLSL|ENDCG)\b")
    global_includes, sub_includes, passes = [], [], []
    in_sub = False
    pass_index = -1
    pass_name = None
    pos = 0
    while True:
        m = token.search(text, pos)
        if not m:
            break
        word = m.group(1)
        if word == "SubShader":
            in_sub, sub_includes, pass_index = True, [], -1
            pos = m.end()
        elif word == "Pass":
            pass_index += 1
            nm = re.match(r'\s*\{[^{}]*?Name\s+"([^"]+)"', text[m.end():m.end() + 400])
            pass_name = nm.group(1) if nm else None
            pos = m.end()
        elif word in ("CGPROGRAM", "CGINCLUDE"):
            fail_setup(f"{path}: {word} blocks are not supported here; URP shaders use HLSL.")
        else:
            end = text.find("ENDHLSL", m.end())
            if end < 0:
                fail_setup(f"{path}: {word} has no ENDHLSL")
            body = text[m.end():end]
            line = text.count("\n", 0, m.end()) + 1
            if word == "HLSLINCLUDE":
                (sub_includes if in_sub else global_includes).append((body, line))
            else:
                label = pass_name or f"pass {pass_index}"
                passes.append((label, global_includes + sub_includes + [(body, line)]))
            pos = end + len("ENDHLSL")
    return shader_name, passes


PRAGMA = re.compile(r"^\s*#\s*pragma\s+(\S+)(.*)$", re.M)


def read_pragmas(blocks):
    """Entry points, target, and keyword sets (each with the stages it applies to)."""
    info = {"vertex": None, "fragment": None, "target": 2.5, "sets": [], "unsupported": []}
    for body, _ in blocks:
        for m in PRAGMA.finditer(body):
            kind, rest = m.group(1), m.group(2).split()
            if kind in ("vertex", "fragment") and rest:
                info[kind] = rest[0]
            elif kind == "target" and rest:
                try:
                    info["target"] = float(rest[0])
                except ValueError:
                    pass
            elif kind in BUILTIN_SETS:
                info["sets"].append((list(BUILTIN_SETS[kind]), ("vertex", "fragment")))
            elif re.match(r"(multi_compile|shader_feature)(_local)?(_vertex|_fragment)?$", kind):
                stage = "vertex" if kind.endswith("_vertex") else "fragment" if kind.endswith("_fragment") else None
                stages = (stage,) if stage else ("vertex", "fragment")
                words = rest or ["_"]
                if kind.startswith("shader_feature") and len(words) == 1 and words[0] != "_":
                    words = ["_"] + words  # "shader_feature A" means "_ A"
                info["sets"].append((words, stages))
            elif kind.startswith("dynamic_branch"):
                info["unsupported"].append(kind)
    return info


def variants(sets, stage):
    """Default keywords, then each other keyword on its own: list of (label, [keywords])."""
    defaults = []
    for words, stages in sets:
        if stage in stages and words[0] not in ("_", "__"):
            defaults.append(words[0])
    out = [("default keywords", defaults)]
    for words, stages in sets:
        if stage not in stages:
            continue
        for w in words[1:]:
            if w in ("_", "__"):
                continue
            kws = [d for d in defaults if d not in words] + [w]
            out.append((w, kws))
    return out


def copy_includes(src, dst):
    """Copy only the files a shader can include, keeping the folder layout."""
    count = 0
    for dirpath, dirnames, filenames in os.walk(src):
        dirnames[:] = [d for d in dirnames if not d.startswith(".") and not d.endswith("~")]
        for f in filenames:
            if f.lower().endswith(INCLUDE_EXTS) or f.endswith(".shader"):
                rel = os.path.relpath(os.path.join(dirpath, f), src)
                target = os.path.join(dst, rel)
                os.makedirs(os.path.dirname(target), exist_ok=True)
                shutil.copyfile(os.path.join(dirpath, f), target)
                count += 1
    return count


def fetch_package(name, version, dest):
    """Download a package from Unity's registry and unpack it. Returns its folder."""
    with urllib.request.urlopen(f"{REGISTRY}/{name}", timeout=60) as r:
        doc = json.load(r)
    versions = doc.get("versions", {})
    chosen = version if version in versions else None
    if chosen is None:
        mm = ".".join(version.split(".")[:2]) + "."
        same = [v for v in versions if v.startswith(mm) and re.match(r"^[\d.]+$", v)]
        if not same:
            fail_setup(f"{name}: no {version} and no other {mm}x in {REGISTRY}")
        chosen = max(same, key=lambda v: [int(x) for x in v.split(".")])
        print(f"::warning::{name} {version} is not in {REGISTRY}; using {chosen}")
    url = versions[chosen]["dist"]["tarball"]
    tgz = os.path.join(dest, f"{name}-{chosen}.tgz")
    print(f"Downloading {name} {chosen}")
    with urllib.request.urlopen(url, timeout=300) as r, open(tgz, "wb") as f:
        shutil.copyfileobj(r, f)
    folder = os.path.join(dest, name)
    with tarfile.open(tgz) as t:
        t.extractall(folder, filter="data")
    return os.path.join(folder, "package")


def find_fxc():
    found = sorted(glob.glob(r"C:\Program Files (x86)\Windows Kits\10\bin\10.*\x64\fxc.exe"))
    if found:
        return found[-1]
    return shutil.which("fxc") or fail_setup("FXC not found; pass --fxc")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--urp", help="a local com.unity.render-pipelines.universal folder")
    ap.add_argument("--core", help="a local com.unity.render-pipelines.core folder")
    ap.add_argument("--urp-version", help="download URP and Core at this version")
    ap.add_argument("--unity", required=True, help="Unity version these packages belong to")
    ap.add_argument("--fxc", help="path to fxc.exe (found in the Windows SDK if left out)")
    here = os.path.dirname(os.path.abspath(__file__))
    ap.add_argument("--package", default=os.path.join(here, "..", "..", "com.terraforge.companion"))
    ap.add_argument("--work", default="unity-shader-work")
    args = ap.parse_args()

    package = os.path.abspath(args.package)
    work = os.path.abspath(args.work)
    if os.path.exists(work):
        shutil.rmtree(work)
    os.makedirs(work)
    if not (args.urp and args.core):
        if not args.urp_version:
            fail_setup("Pass --urp-version, or --urp and --core")
        downloads = os.path.join(work, "downloads")
        os.makedirs(downloads)
        args.urp = fetch_package("com.unity.render-pipelines.universal", args.urp_version, downloads)
        args.core = fetch_package("com.unity.render-pipelines.core", args.urp_version, downloads)
    fxc = args.fxc or find_fxc()
    print(f"FXC: {fxc}")
    root = os.path.join(work, "root")
    pk = os.path.join(root, "Packages")
    for src, name in ((args.urp, "com.unity.render-pipelines.universal"),
                      (args.core, "com.unity.render-pipelines.core"),
                      (package, "com.terraforge.companion")):
        if not os.path.isdir(os.path.join(src, "ShaderLibrary" if "unity." in name else "Runtime")):
            fail_setup(f"{src} does not look like {name}")
        n = copy_includes(src, os.path.join(pk, name))
        print(f"{name}: {n} shader files from {src}")
    out_dir = os.path.join(work, "out")
    os.makedirs(out_dir)

    version_define = f"UNITY_VERSION={unity_version_number(args.unity)}"
    shaders = sorted(glob.glob(os.path.join(pk, "com.terraforge.companion", "**", "*.shader"), recursive=True))
    if not shaders:
        fail_setup("No .shader files in the package")

    failures, compiles, warnings = [], 0, 0
    for shader_path in shaders:
        rel = os.path.relpath(shader_path, os.path.join(pk, "com.terraforge.companion"))
        shader_name, passes = parse_shader(shader_path)
        print(f"\n=== {shader_name} ({rel}): {len(passes)} passes ===", flush=True)
        for p_index, (label, blocks) in enumerate(passes):
            info = read_pragmas(blocks)
            if info["unsupported"]:
                print(f"::warning::{rel} {label}: not checked here: {', '.join(info['unsupported'])}")
            # The program as Unity hands it to the compiler: HLSLINCLUDE blocks, then the pass.
            # #line names the .shader itself, so errors point at it and relative includes still
            # resolve from its folder.
            line_file = shader_path.replace("\\", "/")
            parts = []
            for body, line in blocks:
                body = re.sub(r"#\s*include_with_pragmas\b", "#include", body)
                parts.append(f'#line {line} "{line_file}"\n{body}')
            source = "\n".join(parts)
            # Written beside the .shader so its relative #includes resolve as in Unity.
            wrapper = os.path.join(os.path.dirname(shader_path), f"__tf_check_{p_index}.hlsl")
            with open(wrapper, "w", encoding="utf-8") as f:
                f.write(source)
            target = info["target"]
            model = "5_0" if target >= 4.5 else "4_0"
            for stage, prefix, stage_define in (("vertex", "vs", "SHADER_STAGE_VERTEX"),
                                                ("fragment", "ps", "SHADER_STAGE_FRAGMENT")):
                entry = info[stage]
                if not entry:
                    failures.append(f"{rel} {label}: no #pragma {stage}")
                    print(f"::error::{rel} {label}: no #pragma {stage}")
                    continue
                for v_label, keywords in variants(info["sets"], stage):
                    defines = UNITY_DEFINES + [version_define, stage_define,
                                               f"SHADER_TARGET={int(round(target * 10))}"] + keywords
                    cmd = [fxc, "/nologo", "/T", f"{prefix}_{model}", "/E", entry, "/O3",
                           "/I", root, "/Fo", os.path.join(out_dir, "x.cso")]
                    for d in defines:
                        cmd += ["/D", d if "=" in d else d + "=1"]
                    cmd.append(wrapper)
                    compiles += 1
                    res = subprocess.run(cmd, capture_output=True, text=True)
                    what = f"{rel} {label} {stage} ({v_label})"
                    lines = [ln for ln in (res.stdout + res.stderr).splitlines()
                             if ln.strip() and "X3568" not in ln  # unknown #pragma: Unity's own
                             and "compilation object save succeeded" not in ln]
                    for ln in lines:
                        for r in (root + os.sep, root.replace("\\", "/") + "/", root):
                            ln = ln.replace(r, "")
                        if "error" in ln:
                            print(f"::error::{what}: {ln}")
                        elif "warning" in ln:
                            warnings += 1
                            print(f"::warning::{what}: {ln}")
                    if res.returncode != 0:
                        failures.append(what)
                        print(f"FAILED: {what}")
                    else:
                        print(f"OK: {what}")
            os.remove(wrapper)

    print(f"\n{compiles} compiles, {warnings} warnings, {len(failures)} failures.")
    if failures:
        print("Failed:\n  " + "\n  ".join(failures))
        sys.exit(1)
    print("All shaders compiled.")


if __name__ == "__main__":
    main()
