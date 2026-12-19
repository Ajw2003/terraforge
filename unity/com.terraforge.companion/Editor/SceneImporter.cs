using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using UnityEditor;
using UnityEngine;

namespace TerraForge.EditorTools
{
    /// <summary>What an import will make, worked out before anything changes (shown as the preview).</summary>
    public class ImportPlan
    {
        public string folder;
        public SceneFile scene;
        public readonly List<string> willMake = new List<string>();
        public readonly List<string> problems = new List<string>();
        public TerraForgeScene replaces;
        /// <summary>The scene's sound (scene.json's "sound"), or null when it has none.</summary>
        public SoundPlan sound;
        public bool CanImport => scene != null && problems.Count == 0;
    }

    /// <summary>Brings a TerraForge export folder into the open Unity scene.</summary>
    public static class SceneImporter
    {
        public const string GeneratedRoot = "Assets/TerraForge";

        /// <summary>Full path of a bundle folder given as stored (absolute, or relative to the Unity project).</summary>
        public static string FullPath(string folder) =>
            string.IsNullOrEmpty(folder) ? "" : Path.GetFullPath(Path.IsPathRooted(folder) ? folder : Path.Combine(Directory.GetCurrentDirectory(), folder));

        /// <summary>Path to store: relative to the project when the folder is inside it.</summary>
        public static string StoredPath(string fullPath)
        {
            string project = Path.GetFullPath(Directory.GetCurrentDirectory()) + Path.DirectorySeparatorChar;
            string full = Path.GetFullPath(fullPath);
            return full.StartsWith(project, StringComparison.OrdinalIgnoreCase)
                ? full.Substring(project.Length).Replace('\\', '/')
                : full;
        }

        public static ImportPlan Plan(string folder)
        {
            var plan = new ImportPlan { folder = StoredPath(folder) };
            string full = FullPath(folder);
            try
            {
                plan.scene = SceneBundle.ReadScene(full);
            }
            catch (Exception e)
            {
                plan.problems.Add(e.Message);
                return plan;
            }
            SceneFile s = plan.scene;

            if (s.terrain.Present)
            {
                plan.willMake.Add($"Ground: {s.terrain.SizeX:0.#} × {s.terrain.SizeZ:0.#} m ({s.terrain.width} × {s.terrain.depth} points, {s.terrain.layers.Length} paint layers)");
                CheckFile(plan, full, s.terrain.heights, s.terrain.width * s.terrain.depth * 4, "ground heights");
                foreach (var layer in s.terrain.layers)
                    CheckFile(plan, full, layer.weights, s.terrain.width * s.terrain.depth, $"paint layer \"{layer.name}\"");
            }
            else
                plan.willMake.Add("Ground: none in this export");

            if (s.objects.Length > 0)
            {
                int kinds = s.objects.Select(o => o.asset).Distinct().Count();
                plan.willMake.Add($"Objects: {s.objects.Length:N0} ({kinds} kinds), each one a GameObject you can move");
            }

            if (s.plants.Present)
            {
                long estimate = 0;
                foreach (var kind in s.plants.kinds)
                {
                    string path = SceneBundle.Resolve(full, kind.coverage);
                    int cells = s.plants.width * s.plants.depth;
                    if (CheckFile(plan, full, kind.coverage, cells, $"plant coverage \"{kind.asset}\""))
                    {
                        var d = kind.WithDefaults();
                        double slotsPerCell = (double)s.plants.cell_size * s.plants.cell_size / (d.slot * d.slot);
                        estimate += (long)(File.ReadAllBytes(path).Sum(b => (long)b) / 255.0 * d.per_slot * slotsPerCell);
                    }
                }
                plan.willMake.Add($"Plants: {s.plants.kinds.Length} kinds, about {estimate:N0} plants");
            }

            if (!string.IsNullOrEmpty(s.weather))
            {
                if (File.Exists(SceneBundle.Resolve(full, s.weather)))
                    plan.willMake.Add(WeatherBridge.Installed
                        ? "Sky and weather from weather.json"
                        : "Sky and weather: skipped, the weather part of this package is not installed yet");
                else
                    plan.problems.Add($"scene.json names {s.weather}, but that file is missing.");
            }

            if (!string.IsNullOrEmpty(s.water))
            {
                string wpath = SceneBundle.Resolve(full, s.water);
                if (wpath == null || !File.Exists(wpath))
                    plan.problems.Add($"scene.json names {s.water}, but that file is missing.");
                else
                {
                    try
                    {
                        var wf = WaterFile.FromJson(File.ReadAllText(wpath));
                        int rivers = wf.bodies.Count(b => b.IsRiver);
                        plan.willMake.Add($"Water: {wf.bodies.Length - rivers} lakes and {rivers} rivers from {s.water}");
                        if (WaterNeedsSettings(out string which))
                            plan.willMake.Add($"Water: turn on {which} in your URP settings asset, or the water looks flat");
                    }
                    catch (Exception e)
                    {
                        plan.problems.Add($"{s.water} could not be read: {e.Message}");
                    }
                }
            }

            if (!string.IsNullOrEmpty(s.sound))
            {
                string spath = SceneBundle.Resolve(full, s.sound);
                if (spath == null || !File.Exists(spath))
                    plan.problems.Add($"scene.json names {s.sound}, but that file is missing.");
                else
                {
                    plan.sound = SoundImporter.Plan(spath);
                    plan.willMake.AddRange(plan.sound.willMake);
                    plan.problems.AddRange(plan.sound.problems.Select(p => $"{s.sound}: {p}"));
                }
            }

            foreach (var a in s.assets.Where(a => a.material != null && a.material.Present))
            {
                if (MaterialImporter.Read(full, a.material, out string problem) == null)
                    plan.problems.Add($"Material for \"{(string.IsNullOrEmpty(a.name) ? a.id : a.name)}\": {problem}");
                else
                    plan.willMake.Add($"Material \"{a.material.name}\" on every {(string.IsNullOrEmpty(a.name) ? a.id : a.name)}");
            }

            plan.replaces = TerraForgeFind.All<TerraForgeScene>()
                .FirstOrDefault(x => FullPath(x.bundleFolder) == full);
            return plan;
        }

        static bool CheckFile(ImportPlan plan, string folder, string relative, int expectedBytes, string what)
        {
            string path = SceneBundle.Resolve(folder, relative);
            if (path == null || !File.Exists(path))
            {
                plan.problems.Add($"The {what} file is missing ({relative}).");
                return false;
            }
            long size = new FileInfo(path).Length;
            if (size != expectedBytes)
            {
                plan.problems.Add($"The {what} file has {size:N0} bytes; scene.json says it should have {expectedBytes:N0}.");
                return false;
            }
            return true;
        }

        public static TerraForgeScene Import(ImportPlan plan)
        {
            if (!plan.CanImport)
                throw new InvalidOperationException("This export has problems; fix them before importing.");
            SceneFile s = plan.scene;
            string full = FullPath(plan.folder);
            string displayName = string.IsNullOrEmpty(s.name) ? Path.GetFileName(full.TrimEnd('/', '\\')) : s.name;
            string assetFolder = EnsureFolder(GeneratedRoot + "/" + SafeName(displayName));

            Undo.IncrementCurrentGroup();
            int group = Undo.GetCurrentGroup();

            // Sound from this bundle imported on its own earlier, outside the scene being replaced.
            GameObject oldSound = plan.sound?.replaces;
            if (oldSound != null && (plan.replaces == null || !oldSound.transform.IsChildOf(plan.replaces.transform)))
                Undo.DestroyObjectImmediate(oldSound);
            if (plan.replaces != null)
                Undo.DestroyObjectImmediate(plan.replaces.gameObject);

            var rootGo = new GameObject("TerraForge: " + displayName);
            Undo.RegisterCreatedObjectUndo(rootGo, "Import TerraForge scene");
            var root = rootGo.AddComponent<TerraForgeScene>();
            root.bundleFolder = plan.folder;
            root.sceneName = displayName;
            root.assets = s.assets.ToList();

            if (s.terrain.Present)
                MakeTerrain(root, s.terrain, full, assetFolder);

            var meshes = new Dictionary<string, Mesh>();
            var prefabs = new Dictionary<string, GameObject>();
            ResolveAssets(root, s, full, assetFolder, meshes, prefabs);

            foreach (var a in s.assets.Where(a => a.material != null && a.material.Present))
            {
                Material m = MaterialImporter.Load(full, a.material);
                if (m != null)
                    root.materials.Add(new AssetMaterial { asset = a.id, material = m });
            }

            var objectsGo = new GameObject("Objects");
            objectsGo.transform.SetParent(rootGo.transform, false);
            root.objectsParent = objectsGo.transform;
            foreach (var info in s.objects)
            {
                MakeObject(root, info, meshes, prefabs);
                root.lastObjectId = Math.Max(root.lastObjectId, info.id);
            }

            if (s.plants.Present)
            {
                var plants = rootGo.AddComponent<TerraForgePlants>();
                plants.cellSize = s.plants.cell_size;
                plants.cellsX = s.plants.width;
                plants.cellsZ = s.plants.depth;
                plants.sink = s.plants.sink;
                Material plantMat = SharedMaterial("TerraForge Plants", PlantMaterials.PlantShaderName, sway: 1f);
                foreach (var k in s.plants.kinds)
                {
                    var kind = PlantKind.From(k);
                    kind.coverage = SceneBundle.ReadBytes(SceneBundle.Resolve(full, k.coverage), s.plants.width * s.plants.depth);
                    kind.mesh = MeshFor(k.asset, s, full, assetFolder, meshes);
                    kind.material = plantMat;
                    plants.kinds.Add(kind);
                }
                plants.MarkChanged();
            }

            if (!string.IsNullOrEmpty(s.weather) && WeatherBridge.Installed)
            {
                Component weather = WeatherBridge.FindInScene() ?? WeatherBridge.AddTo(rootGo);
                WeatherBridge.LoadJson(weather, File.ReadAllText(SceneBundle.Resolve(full, s.weather)));
            }

            if (!string.IsNullOrEmpty(s.water))
                MakeWater(root, SceneBundle.Resolve(full, s.water), assetFolder);

            // The scene's own sounds go with it; replacing the scene above already took out the old ones.
            if (plan.sound != null)
                SoundImporter.Build(plan.sound, rootGo.transform, displayName);

            root.RefreshGroundColor();
            Undo.CollapseUndoOperations(group);
            Undo.SetCurrentGroupName("Import TerraForge scene " + displayName);
            Selection.activeGameObject = rootGo;
            return root;
        }

        // ---------- terrain ----------

        /// <summary>Unity needs a square heightmap of 2^n + 1 points; pick the smallest that holds every TerraForge point.</summary>
        public static int UnityResolution(int width, int depth)
        {
            int need = Math.Max(width, depth), r = 33;
            while (r < need && r < 4097)
                r = (r - 1) * 2 + 1;
            return r;
        }

        static void MakeTerrain(TerraForgeScene root, TerrainInfo t, string full, string assetFolder)
        {
            float[] heights = SceneBundle.ReadFloats(SceneBundle.Resolve(full, t.heights), t.width * t.depth);
            float lo = heights.Min(), hi = heights.Max();
            float range = Mathf.Max(hi - lo, 1f);
            // Room above and below, so Unity's sculpt tools can raise and lower past the exported range.
            float bottom = lo - range * 0.25f - 5f;
            float height = range * 1.5f + 10f;

            int res = UnityResolution(t.width, t.depth);
            var data = new TerrainData { heightmapResolution = res };
            data.size = new Vector3(t.SizeX, height, t.SizeZ);
            var grid = new float[res, res];
            for (int b = 0; b < res; b++)
                for (int a = 0; a < res; a++)
                {
                    // Unity local x runs from TerraForge x = SizeX down to 0 (the X flip).
                    float tfX = t.SizeX - a / (float)(res - 1) * t.SizeX;
                    float tfZ = b / (float)(res - 1) * t.SizeZ;
                    float h = SampleHeights(heights, t.width, t.depth, t.spacing, tfX, tfZ);
                    grid[b, a] = Mathf.Clamp01((h - bottom) / height);
                }
            data.SetHeights(0, 0, grid);
            data.name = root.sceneName + " ground";
            string path = AssetDatabase.GenerateUniqueAssetPath(assetFolder + "/Ground.asset");
            AssetDatabase.CreateAsset(data, path);

            GameObject terrainGo = Terrain.CreateTerrainGameObject(data);
            terrainGo.name = "Ground";
            terrainGo.transform.SetParent(root.transform, false);
            terrainGo.transform.position = new Vector3(-t.SizeX, bottom, 0f);
            Terrain terrain = terrainGo.GetComponent<Terrain>();
            terrain.drawInstanced = false;
            terrain.drawTreesAndFoliage = false;
            terrain.shadowCastingMode = UnityEngine.Rendering.ShadowCastingMode.Off;
            terrain.materialTemplate = SharedMaterial("TerraForge Ground", PlantMaterials.GroundShaderName, sway: 0f);
            root.terrain = terrain;
            root.pointsX = t.width;
            root.pointsZ = t.depth;
            root.spacing = t.spacing;

            foreach (var layer in t.layers)
            {
                root.layers.Add(new GroundLayer
                {
                    name = layer.name,
                    color = layer.Linear,
                    file = layer.weights,
                    weights = SceneBundle.ReadBytes(SceneBundle.Resolve(full, layer.weights), t.width * t.depth),
                });
            }
            if (t.layers.Length == 0 && !string.IsNullOrEmpty(t.ground_color))
                root.bakedGroundColor = BakedColor(root, SceneBundle.Resolve(full, t.ground_color), assetFolder);
        }

        /// <summary>Bilinear height at TerraForge (x, z) from the exported grid.</summary>
        public static float SampleHeights(float[] h, int w, int d, float spacing, float x, float z)
        {
            float gx = Mathf.Clamp(x / spacing, 0, w - 1), gz = Mathf.Clamp(z / spacing, 0, d - 1);
            int x0 = Mathf.Min((int)gx, w - 2), z0 = Mathf.Min((int)gz, d - 2);
            float fx = gx - x0, fz = gz - z0;
            float a = Mathf.Lerp(h[z0 * w + x0], h[z0 * w + x0 + 1], fx);
            float b = Mathf.Lerp(h[(z0 + 1) * w + x0], h[(z0 + 1) * w + x0 + 1], fx);
            return Mathf.Lerp(a, b, fz);
        }

        static Texture2D BakedColor(TerraForgeScene root, string pngPath, string assetFolder)
        {
            if (pngPath == null || !File.Exists(pngPath))
                return null;
            var src = new Texture2D(2, 2, TextureFormat.RGBA32, false, false);
            src.LoadImage(File.ReadAllBytes(pngPath));
            // PNG is sRGB and +Z up; turn into a linear texture with Unity's column order.
            var tex = new Texture2D(src.width, src.height, TextureFormat.RGBA32, false, true) { wrapMode = TextureWrapMode.Clamp };
            Color[] p = src.GetPixels();
            var outP = new Color[p.Length];
            for (int y = 0; y < src.height; y++)
                for (int x = 0; x < src.width; x++)
                    outP[y * src.width + (src.width - 1 - x)] = p[y * src.width + x].linear;
            tex.SetPixels(outP);
            tex.Apply();
            UnityEngine.Object.DestroyImmediate(src);
            AssetDatabase.CreateAsset(tex, AssetDatabase.GenerateUniqueAssetPath(assetFolder + "/Ground colour.asset"));
            return tex;
        }

        // ---------- objects and meshes ----------

        static void ResolveAssets(TerraForgeScene root, SceneFile s, string full, string assetFolder,
            Dictionary<string, Mesh> meshes, Dictionary<string, GameObject> prefabs)
        {
            foreach (var a in s.assets)
            {
                GameObject prefab = GltfPrefab(full, a.mesh);
                if (prefab != null)
                    prefabs[a.id] = prefab;
            }
        }

        /// <summary>Prefabs for every asset of a scene that has an imported glTF file.</summary>
        public static Dictionary<string, GameObject> PrefabsFor(TerraForgeScene root)
        {
            var d = new Dictionary<string, GameObject>();
            string full = FullPath(root.bundleFolder);
            foreach (var a in root.assets)
            {
                GameObject p = GltfPrefab(full, a.mesh);
                if (p != null)
                    d[a.id] = p;
            }
            return d;
        }

        /// <summary>The imported glTF as a prefab, when the export sits inside Assets and a glTF importer (glTFast) is installed.</summary>
        static GameObject GltfPrefab(string bundleFull, string relative)
        {
            string path = SceneBundle.Resolve(bundleFull, relative);
            if (path == null || !File.Exists(path))
                return null;
            string assetPath = StoredPath(path);
            if (!assetPath.StartsWith("Assets/"))
                return null;
            return AssetDatabase.LoadAssetAtPath<GameObject>(assetPath);
        }

        public static Mesh MeshFor(string assetId, SceneFile s, string full, string assetFolder, Dictionary<string, Mesh> cache)
        {
            if (cache.TryGetValue(assetId, out Mesh m))
                return m;
            var info = s?.assets.FirstOrDefault(a => a.id == assetId);
            GameObject prefab = info != null ? GltfPrefab(full, info.mesh) : null;
            m = prefab != null ? prefab.GetComponentInChildren<MeshFilter>()?.sharedMesh : null;
            if (m == null)
                m = StandInAsset(assetId);
            cache[assetId] = m;
            return m;
        }

        /// <summary>A built-in stand-in mesh saved as an asset, so scenes keep it after reopening.</summary>
        public static Mesh StandInAsset(string assetId)
        {
            string folder = EnsureFolder(GeneratedRoot + "/Stand-ins");
            string path = $"{folder}/{SafeName(string.IsNullOrEmpty(assetId) ? "object" : assetId)}.asset";
            var existing = AssetDatabase.LoadAssetAtPath<Mesh>(path);
            if (existing != null)
                return existing;
            Mesh copy = UnityEngine.Object.Instantiate(PlaceholderMeshes.For(assetId));
            copy.hideFlags = HideFlags.None;
            copy.name = "Stand-in " + assetId;
            AssetDatabase.CreateAsset(copy, path);
            return copy;
        }

        public static GameObject MakeObject(TerraForgeScene root, ObjectInfo info,
            Dictionary<string, Mesh> meshes, Dictionary<string, GameObject> prefabs)
        {
            GameObject go;
            if (prefabs != null && prefabs.TryGetValue(info.asset, out GameObject prefab))
                go = (GameObject)PrefabUtility.InstantiatePrefab(prefab);
            else
            {
                go = new GameObject();
                go.AddComponent<MeshFilter>().sharedMesh = meshes != null && meshes.TryGetValue(info.asset, out Mesh m) ? m : StandInAsset(info.asset);
                var r = go.AddComponent<MeshRenderer>();
                r.sharedMaterial = SharedMaterial("TerraForge Objects", PlantMaterials.PlantShaderName, sway: 0f);
                r.shadowCastingMode = UnityEngine.Rendering.ShadowCastingMode.Off;
            }
            Material chosen = root.MaterialFor(info.asset);
            if (chosen != null)
                MaterialImporter.PutOn(go, chosen, undo: false);
            AssetInfo a = root.FindAsset(info.asset);
            go.name = a != null && !string.IsNullOrEmpty(a.name) ? a.name : info.asset;
            go.transform.SetParent(root.objectsParent, false);
            var tfo = go.AddComponent<TerraForgeObject>();
            tfo.Apply(info, root);
            Undo.RegisterCreatedObjectUndo(go, "Add object");
            return go;
        }

        // ---------- water ----------

        /// <summary>Lakes and rivers with TerraForgeWater, from a copy of water.json kept with the scene's assets.</summary>
        static void MakeWater(TerraForgeScene root, string waterPath, string assetFolder)
        {
            string stored = StoredPath(waterPath);
            if (!stored.StartsWith("Assets/"))
            {
                stored = assetFolder + "/water.json";
                File.Copy(waterPath, FullPath(stored), true);
                AssetDatabase.ImportAsset(stored, ImportAssetOptions.ForceSynchronousImport);
            }
            var go = new GameObject("Water");
            go.transform.SetParent(root.transform, false);
            var water = go.AddComponent<TerraForgeWater>();
            water.waterJson = AssetDatabase.LoadAssetAtPath<TextAsset>(stored);
            if (water.waterJson != null)
                water.Build();
            else
                water.LoadJson(File.ReadAllText(waterPath));
        }

        /// <summary>The water shader reads the depth and opaque textures; true and their names when URP has one turned off.</summary>
        public static bool WaterNeedsSettings(out string which)
        {
            var missing = new List<string>();
            object asset = UnityEngine.Rendering.GraphicsSettings.currentRenderPipeline;
            if (asset != null)
            {
                if (asset.GetType().GetProperty("supportsCameraDepthTexture")?.GetValue(asset) is bool depth && !depth)
                    missing.Add("Depth Texture");
                if (asset.GetType().GetProperty("supportsCameraOpaqueTexture")?.GetValue(asset) is bool opaque && !opaque)
                    missing.Add("Opaque Texture");
            }
            which = string.Join(" and ", missing);
            return missing.Count > 0;
        }

        // ---------- shared assets ----------

        public static Material SharedMaterial(string name, string shaderName, float sway)
        {
            string folder = EnsureFolder(GeneratedRoot + "/Materials");
            string path = $"{folder}/{name}.mat";
            var mat = AssetDatabase.LoadAssetAtPath<Material>(path);
            if (mat != null)
                return mat;
            Shader shader = Shader.Find(shaderName);
            if (shader == null)
            {
                TerraForgeNotices.Add($"The shader \"{shaderName}\" is not installed yet, so \"{name}\" uses Unity's Lit look for now.");
                shader = Shader.Find(shaderName == PlantMaterials.GroundShaderName
                    ? "Universal Render Pipeline/Terrain/Lit"
                    : "Universal Render Pipeline/Lit");
            }
            mat = new Material(shader) { name = name, enableInstancing = true };
            if (mat.HasProperty("_Sway"))
                mat.SetFloat("_Sway", sway);
            AssetDatabase.CreateAsset(mat, path);
            return mat;
        }

        public static string EnsureFolder(string assetPath)
        {
            string[] parts = assetPath.Split('/');
            string current = parts[0];
            for (int i = 1; i < parts.Length; i++)
            {
                string next = current + "/" + parts[i];
                if (!AssetDatabase.IsValidFolder(next))
                    AssetDatabase.CreateFolder(current, parts[i]);
                current = next;
            }
            return current;
        }

        public static string SafeName(string s)
        {
            foreach (char c in Path.GetInvalidFileNameChars())
                s = s.Replace(c, '_');
            return s.Trim().Length == 0 ? "Scene" : s.Trim();
        }
    }
}
