using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using UnityEditor;
using UnityEngine;

namespace TerraForge.EditorTools
{
    // ---------- terraforge-library.json, as TerraForge writes it (see docs/LIBRARY.md) ----------

    [Serializable]
    public class LibraryManifest
    {
        public string format;
        public int version;
        public string axes;
        public LibraryAsset[] assets = new LibraryAsset[0];
    }

    [Serializable]
    public class LibraryAsset
    {
        public string key;
        public string name;
        public string category;
        public string folder;
        public string[] tags = new string[0];
        public bool favourite;
        public float height;
        public string prefab;
        public LibraryMaterial material;
        public LibraryLod[] lods = new LibraryLod[0];
    }

    [Serializable]
    public class LibraryMaterial
    {
        public string name;
        public string shader;
        public bool vertex_colours;
        public bool two_sided;
        public float sway;
        public string material_file;
    }

    [Serializable]
    public class LibraryLod
    {
        public string file;
        public int triangles;
        public float keep_percent;
        /// <summary>Unity's LODGroup "screen relative transition height", 0 to 1.</summary>
        public float screen_height;
    }

    /// <summary>What a library build will make, worked out before anything changes.</summary>
    public class LibraryPlan
    {
        public LibraryManifest manifest;
        public readonly List<string> willMake = new List<string>();
        public readonly List<string> problems = new List<string>();
        public bool CanBuild => manifest != null && manifest.assets.Length > 0 && problems.Count == 0;
    }

    /// <summary>
    /// Turns the models TerraForge's Library sends (one .glb per detail level and a
    /// terraforge-library.json beside them) into prefabs with a LOD Group.
    /// The .glb files are read by glTFast, which also turns them to Unity's axes.
    /// </summary>
    public static class LibraryImporter
    {
        public const string Folder = SceneImporter.GeneratedRoot + "/Library";
        public const string ManifestFile = "terraforge-library.json";
        public const string Format = "terraforge.library";
        public static string ManifestPath => Folder + "/" + ManifestFile;

        public static bool BuildByItself
        {
            get => EditorPrefs.GetBool("TerraForge.Library.BuildByItself", true);
            set => EditorPrefs.SetBool("TerraForge.Library.BuildByItself", value);
        }

        /// <summary>The last thing a build did, for the Library tab's status.</summary>
        public static string LastResult = "";

        public static LibraryManifest Read()
        {
            if (!File.Exists(ManifestPath))
                return null;
            var m = JsonUtility.FromJson<LibraryManifest>(File.ReadAllText(ManifestPath));
            if (m == null || m.format != Format)
                throw new FormatException($"{ManifestPath} is not a TerraForge library list.");
            if (m.version > 1)
                throw new FormatException($"{ManifestPath} was written by a newer TerraForge (version {m.version}). Update the TerraForge companion package.");
            return m;
        }

        public static LibraryPlan Plan()
        {
            var plan = new LibraryPlan();
            try
            {
                plan.manifest = Read();
            }
            catch (Exception e)
            {
                plan.problems.Add(e.Message);
                return plan;
            }
            if (plan.manifest == null)
            {
                plan.problems.Add("Nothing sent yet. In TerraForge, use Prepare models > Send to Unity and pick this project.");
                return plan;
            }
            bool reader = false;
            foreach (var a in plan.manifest.assets)
            {
                if (a.lods.Length == 0)
                {
                    plan.problems.Add($"{a.name} has no detail levels in the list.");
                    continue;
                }
                foreach (var lod in a.lods)
                {
                    string path = Folder + "/" + lod.file;
                    if (!File.Exists(path))
                        plan.problems.Add($"{a.name}: the file {lod.file} is missing. Send it again from TerraForge.");
                    else if (AssetDatabase.LoadAssetAtPath<GameObject>(path) != null)
                        reader = true;
                }
                string levels = a.lods.Length == 1 ? "1 level" : $"{a.lods.Length} levels";
                string tris = string.Join(", ", a.lods.Select(l => l.triangles.ToString("N0")));
                plan.willMake.Add($"{a.prefab}: {levels} ({tris} triangles)");
            }
            if (!reader && plan.problems.Count == 0)
                plan.problems.Add("Unity can't read .glb files yet. Install glTFast (Window > Package Manager > Add package by name: com.unity.cloud.gltfast), then build again.");
            return plan;
        }

        /// <summary>Makes or updates one prefab per model. Returns how many were made.</summary>
        public static int Build(LibraryPlan plan)
        {
            if (!plan.CanBuild)
                return 0;
            int made = 0;
            var skipped = new List<string>();
            foreach (var a in plan.manifest.assets)
            {
                try
                {
                    if (BuildOne(a))
                        made++;
                    else
                        skipped.Add(a.name);
                }
                catch (Exception e)
                {
                    skipped.Add(a.name);
                    TerraForgeNotices.Add($"{a.name}: {e.Message}");
                }
            }
            AssetDatabase.SaveAssets();
            LastResult = $"Made or updated {made} prefab{(made == 1 ? "" : "s")} in {Folder}.";
            if (skipped.Count > 0)
                LastResult += $" Left out: {string.Join(", ", skipped)} (see Notices).";
            return made;
        }

        static bool BuildOne(LibraryAsset a)
        {
            // One child per level, each a copy of its .glb (kept linked, so a new send updates it).
            var root = new GameObject(a.name);
            try
            {
                var lods = new List<LOD>();
                float last = 1f;
                for (int i = 0; i < a.lods.Length; i++)
                {
                    LibraryLod l = a.lods[i];
                    var source = AssetDatabase.LoadAssetAtPath<GameObject>(Folder + "/" + l.file);
                    if (source == null)
                    {
                        TerraForgeNotices.Add($"{a.name}: Unity could not read {l.file}.");
                        return false;
                    }
                    var level = (GameObject)PrefabUtility.InstantiatePrefab(source);
                    level.name = $"{a.name}_LOD{i}";
                    level.transform.SetParent(root.transform, false);
                    Renderer[] renderers = level.GetComponentsInChildren<Renderer>();
                    if (a.material != null && a.material.vertex_colours)
                    {
                        Material mat = SceneImporter.SharedMaterial(a.material.name, a.material.shader, a.material.sway);
                        foreach (var r in renderers)
                            r.sharedMaterials = Enumerable.Repeat(mat, Math.Max(1, r.sharedMaterials.Length)).ToArray();
                    }
                    // Unity needs each level to switch at a smaller size than the one before.
                    float height = Mathf.Clamp(l.screen_height, 0.0001f, 1f);
                    if (height >= last)
                        height = last * 0.9f;
                    last = height;
                    lods.Add(new LOD(height, renderers));
                }
                var group = root.AddComponent<LODGroup>();
                group.SetLODs(lods.ToArray());
                group.RecalculateBounds();

                string path = Folder + "/" + a.prefab;
                SceneImporter.EnsureFolder(Path.GetDirectoryName(path).Replace('\\', '/'));
                GameObject saved = PrefabUtility.SaveAsPrefabAsset(root, path, out bool ok);
                if (!ok || saved == null)
                {
                    TerraForgeNotices.Add($"{a.name}: Unity could not save {path}.");
                    return false;
                }
                AssetDatabase.SetLabels(saved, Labels(a));
                return true;
            }
            finally
            {
                UnityEngine.Object.DestroyImmediate(root);
            }
        }

        /// <summary>Asset labels, so the Project window's search finds models by tag (l:pirate).</summary>
        static string[] Labels(LibraryAsset a)
        {
            var labels = new List<string> { "TerraForge" };
            if (!string.IsNullOrEmpty(a.category))
                labels.Add(a.category);
            if (a.favourite)
                labels.Add("Favourite");
            labels.AddRange(a.tags ?? new string[0]);
            return labels.Select(l => l.Trim().Replace(' ', '-')).Where(l => l.Length > 0).Distinct().ToArray();
        }
    }

    /// <summary>Builds the prefabs by itself once a new library list has been imported.</summary>
    class LibraryPostprocessor : AssetPostprocessor
    {
        static bool waiting;

        static void OnPostprocessAllAssets(string[] imported, string[] deleted, string[] moved, string[] movedFrom)
        {
            if (waiting || !LibraryImporter.BuildByItself)
                return;
            if (!imported.Any(p => p.Replace('\\', '/') == LibraryImporter.ManifestPath))
                return;
            // Wait until Unity has read the .glb files sent with it.
            waiting = true;
            EditorApplication.delayCall += () =>
            {
                waiting = false;
                LibraryPlan plan = LibraryImporter.Plan();
                if (plan.CanBuild)
                    LibraryImporter.Build(plan);
                else
                {
                    LibraryImporter.LastResult = "New models arrived from TerraForge, but no prefabs were made: " + string.Join(" ", plan.problems);
                    TerraForgeNotices.Add(LibraryImporter.LastResult);
                }
            };
        }
    }
}
