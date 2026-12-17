using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using UnityEditor;
using UnityEngine;

namespace TerraForge.EditorTools
{
    /// <summary>What "Save back to TerraForge" will change, worked out first and shown as the preview.</summary>
    public class SavePlan
    {
        public TerraForgeScene root;
        public string folder;
        public bool weatherChanged;
        public int moved, added, removed;
        public int heightPointsChanged;
        public float[] newHeights;
        public readonly List<string> layersChanged = new List<string>();
        public readonly List<string> plantsChanged = new List<string>();
        public readonly List<string> problems = new List<string>();

        public bool AnyChange => weatherChanged || moved + added + removed > 0 || heightPointsChanged > 0
                                 || layersChanged.Count > 0 || plantsChanged.Count > 0;

        public IEnumerable<string> Lines()
        {
            yield return weatherChanged ? "Sky and weather: changed" : "Sky and weather: no change";
            yield return moved + added + removed > 0
                ? $"Objects: {moved:N0} moved, turned or resized, {added:N0} added, {removed:N0} removed"
                : "Objects: no change";
            yield return heightPointsChanged > 0
                ? $"Ground shape: changed at {heightPointsChanged:N0} points"
                : "Ground shape: no change";
            yield return layersChanged.Count > 0 ? "Ground paint: " + string.Join("; ", layersChanged) : "Ground paint: no change";
            yield return plantsChanged.Count > 0 ? "Plants: " + string.Join("; ", plantsChanged) : "Plants: no change";
        }
    }

    /// <summary>Writes Unity's edits back into the TerraForge export folder, in the same format.</summary>
    public static class SaveBack
    {
        const float HeightTolerance = 0.01f; // metres; smaller differences come from Unity's resampling

        public static SavePlan Plan(TerraForgeScene root)
        {
            var plan = new SavePlan { root = root, folder = SceneImporter.FullPath(root.bundleFolder) };
            SceneFile scene;
            try
            {
                scene = SceneBundle.ReadScene(plan.folder);
            }
            catch (Exception e)
            {
                plan.problems.Add(e.Message);
                return plan;
            }

            // Weather
            Component weather = WeatherBridge.FindInScene();
            if (weather != null)
                plan.weatherChanged = WeatherBridge.DiffersFrom(weather, SceneBundle.Resolve(plan.folder, string.IsNullOrEmpty(scene.weather) ? "weather.json" : scene.weather));

            // Objects
            var before = scene.objects.ToDictionary(o => o.id);
            var seen = new HashSet<long>();
            foreach (var obj in Objects(root))
            {
                ObjectInfo now = obj.ToInfo(root);
                if (now.id == 0 || !seen.Add(now.id) || !before.TryGetValue(now.id, out ObjectInfo old))
                {
                    plan.added++;
                    continue;
                }
                if (Moved(old, now))
                    plan.moved++;
            }
            plan.removed = before.Keys.Count(id => !seen.Contains(id));

            // Ground shape
            if (root.terrain != null && scene.terrain.Present)
            {
                var t = scene.terrain;
                float[] old = SceneBundle.ReadFloats(SceneBundle.Resolve(plan.folder, t.heights), t.width * t.depth);
                float[] now = (float[])old.Clone();
                TerrainData data = root.terrain.terrainData;
                Vector3 pos = root.terrain.transform.position, size = data.size;
                for (int k = 0; k < t.depth; k++)
                    for (int i = 0; i < t.width; i++)
                    {
                        // TerraForge point (i, k) sits at Unity local x = SizeX - i*spacing.
                        float u = (t.SizeX - i * t.spacing) / size.x, v = k * t.spacing / size.z;
                        float h = data.GetInterpolatedHeight(u, v) + pos.y;
                        int at = k * t.width + i;
                        if (Mathf.Abs(h - old[at]) > HeightTolerance)
                        {
                            now[at] = h;
                            plan.heightPointsChanged++;
                        }
                    }
                plan.newHeights = now;
            }

            // Ground paint
            foreach (var layer in root.layers)
            {
                string path = SceneBundle.Resolve(plan.folder, layer.file);
                int changed = CountChanged(path, layer.weights);
                if (changed != 0)
                    plan.layersChanged.Add($"{layer.name} changed at {(changed < 0 ? "every" : changed.ToString("N0"))} points");
            }

            // Plants
            var plants = root.GetComponent<TerraForgePlants>();
            if (plants != null)
                foreach (var kind in plants.kinds)
                {
                    string path = SceneBundle.Resolve(plan.folder, kind.file);
                    int changed = CountChanged(path, kind.coverage);
                    if (changed != 0)
                        plan.plantsChanged.Add($"{kind.asset} changed in {(changed < 0 ? "every" : changed.ToString("N0"))} cells");
                }
            return plan;
        }

        static bool Moved(ObjectInfo a, ObjectInfo b) =>
            Mathf.Abs(a.x - b.x) > 0.001f || Mathf.Abs(a.z - b.z) > 0.001f ||
            Mathf.Abs(a.ground_offset - b.ground_offset) > 0.01f ||
            Mathf.Abs(Mathf.DeltaAngle(a.yaw, b.yaw)) > 0.05f || Mathf.Abs(a.scale - b.scale) > 0.001f ||
            Mathf.Abs(a.slope_follow - b.slope_follow) > 0.001f || a.asset != b.asset;

        /// <summary>Cells that differ from the file; -1 when the file is missing or a different size.</summary>
        static int CountChanged(string path, byte[] now)
        {
            if (path == null || !File.Exists(path))
                return -1;
            byte[] old = File.ReadAllBytes(path);
            if (old.Length != now.Length)
                return -1;
            int n = 0;
            for (int i = 0; i < old.Length; i++)
                if (old[i] != now[i]) n++;
            return n;
        }

        public static IEnumerable<TerraForgeObject> Objects(TerraForgeScene root) =>
            root.GetComponentsInChildren<TerraForgeObject>(true);

        /// <summary>Writes the files. Old files are kept next to them as "name.before-unity".</summary>
        public static void Save(SavePlan plan)
        {
            TerraForgeScene root = plan.root;
            string folder = plan.folder;
            string scenePath = Path.Combine(folder, SceneFile.FileName);
            var doc = (Dictionary<string, object>)MiniJson.Parse(File.ReadAllText(scenePath));

            // Weather
            Component weather = WeatherBridge.FindInScene();
            if (weather != null && plan.weatherChanged)
            {
                string rel = doc.TryGetValue("weather", out object w) && w is string ws && ws.Length > 0 ? ws : "weather.json";
                SceneBundle.WriteText(SceneBundle.Resolve(folder, rel), WeatherBridge.ToJson(weather));
                doc["weather"] = rel;
            }

            // Objects: give new and copied objects fresh ids (Ctrl+D in Unity copies the id too).
            var seen = new HashSet<long>();
            var objects = new List<object>();
            foreach (var obj in Objects(root))
            {
                if (obj.id == 0 || !seen.Add(obj.id))
                {
                    Undo.RecordObject(obj, "Give TerraForge object a number");
                    obj.id = root.NextObjectId();
                    seen.Add(obj.id);
                }
                ObjectInfo o = obj.ToInfo(root);
                objects.Add(new Dictionary<string, object>
                {
                    ["id"] = o.id, ["asset"] = o.asset, ["x"] = o.x, ["z"] = o.z,
                    ["ground_offset"] = o.ground_offset, ["yaw"] = o.yaw, ["scale"] = o.scale,
                    ["slope_follow"] = o.slope_follow,
                });
            }
            doc["objects"] = objects;

            // Ground
            if (doc.TryGetValue("terrain", out object tObj) && tObj is Dictionary<string, object> terrain)
            {
                if (plan.heightPointsChanged > 0 && plan.newHeights != null)
                    SceneBundle.WriteFloats(SceneBundle.Resolve(folder, (string)terrain["heights"]), plan.newHeights);
                var layers = new List<object>();
                for (int i = 0; i < root.layers.Count; i++)
                {
                    GroundLayer layer = root.layers[i];
                    if (string.IsNullOrEmpty(layer.file))
                        layer.file = $"terrain/layer_{i}.u8";
                    string path = SceneBundle.Resolve(folder, layer.file);
                    if (CountChanged(path, layer.weights) != 0)
                        SceneBundle.WriteFile(path, layer.weights);
                    layers.Add(new Dictionary<string, object>
                    {
                        ["name"] = layer.name,
                        ["color"] = new List<object> { layer.color.r, layer.color.g, layer.color.b },
                        ["weights"] = layer.file,
                    });
                }
                if (root.layers.Count > 0)
                    terrain["layers"] = layers;
            }

            // Plants
            var plants = root.GetComponent<TerraForgePlants>();
            if (plants != null && doc.TryGetValue("plants", out object pObj) && pObj is Dictionary<string, object> pdoc)
            {
                var kinds = new List<object>();
                foreach (var kind in plants.kinds)
                {
                    if (string.IsNullOrEmpty(kind.file))
                        kind.file = $"plants/{SceneImporter.SafeName(kind.asset)}.u8";
                    string path = SceneBundle.Resolve(folder, kind.file);
                    if (CountChanged(path, kind.coverage) != 0)
                        SceneBundle.WriteFile(path, kind.coverage);
                    var k = PlantKindDoc(pdoc, kind.asset);
                    k["asset"] = kind.asset;
                    k["coverage"] = kind.file;
                    k.Remove("per_cell"); // the old rule's field, replaced by slot and per_slot
                    k["slot"] = kind.slot;
                    k["per_slot"] = kind.perSlot;
                    k["jitter"] = kind.jitter;
                    k["min_scale"] = kind.minScale;
                    k["max_scale"] = kind.maxScale;
                    k["stiffness"] = kind.stiffness;
                    k["fade_distance"] = kind.fadeDistance;
                    kinds.Add(k);
                }
                pdoc["kinds"] = kinds;
                pdoc["sink"] = plants.sink;
            }

            SceneBundle.WriteText(scenePath, MiniJson.Write(doc));
            EditorUtility.SetDirty(root);
        }

        // Keeps fields a newer TerraForge added to a plant kind.
        static Dictionary<string, object> PlantKindDoc(Dictionary<string, object> plants, string asset)
        {
            if (plants.TryGetValue("kinds", out object list) && list is List<object> l)
                foreach (var item in l)
                    if (item is Dictionary<string, object> d && d.TryGetValue("asset", out object a) && (a as string) == asset)
                        return d;
            return new Dictionary<string, object>();
        }
    }
}
