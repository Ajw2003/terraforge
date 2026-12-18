using System.Collections.Generic;
using System.Linq;
using UnityEditor;
using UnityEngine;

namespace TerraForge.EditorTools
{
    public enum BrushKind { None, Objects, Plants, GroundPaint, Sculpt }
    public enum SizeMode { SameSize, RandomSize, MostlyUsualSize }

    /// <summary>Brush settings, kept between Unity sessions.</summary>
    public class BrushSettings
    {
        public BrushKind active = BrushKind.None;
        public float radius = Pref("Radius", 8f);
        // Objects
        public int assetIndex;
        public float perHundred = Pref("PerHundred", 2f);
        public float gap = Pref("Gap", 2f);
        public SizeMode sizeMode = (SizeMode)EditorPrefs.GetInt("TerraForge.SizeMode", 0);
        public float minSize = Pref("MinSize", 0.8f), maxSize = Pref("MaxSize", 1.3f), usualSize = Pref("UsualSize", 1f);
        public bool randomTurn = EditorPrefs.GetBool("TerraForge.RandomTurn", true);
        public float lean = Pref("Lean", 0f);
        public bool eraseEveryKind = EditorPrefs.GetBool("TerraForge.EraseEveryKind", false);
        // Plants and ground paint
        public int plantIndex, layerIndex;
        public float strength = Pref("Strength", 0.5f);
        public float fillTo = Pref("FillTo", 1f);

        static float Pref(string key, float fallback) => EditorPrefs.GetFloat("TerraForge." + key, fallback);

        public void Save()
        {
            EditorPrefs.SetFloat("TerraForge.Radius", radius);
            EditorPrefs.SetFloat("TerraForge.PerHundred", perHundred);
            EditorPrefs.SetFloat("TerraForge.Gap", gap);
            EditorPrefs.SetInt("TerraForge.SizeMode", (int)sizeMode);
            EditorPrefs.SetFloat("TerraForge.MinSize", minSize);
            EditorPrefs.SetFloat("TerraForge.MaxSize", maxSize);
            EditorPrefs.SetFloat("TerraForge.UsualSize", usualSize);
            EditorPrefs.SetBool("TerraForge.RandomTurn", randomTurn);
            EditorPrefs.SetFloat("TerraForge.Lean", lean);
            EditorPrefs.SetBool("TerraForge.EraseEveryKind", eraseEveryKind);
            EditorPrefs.SetFloat("TerraForge.Strength", strength);
            EditorPrefs.SetFloat("TerraForge.FillTo", fillTo);
        }
    }

    /// <summary>
    /// The Scene view brushes: left mouse adds, Shift + left mouse removes. Every stroke is one step
    /// in Unity's undo list with a plain name. A ring with a count shows what a click will do first.
    /// Alt + mouse still moves the Scene view camera.
    /// </summary>
    [InitializeOnLoad]
    public static class Brushes
    {
        public static readonly BrushSettings Settings = new BrushSettings();
        public static TerraForgeScene Scene;
        public static string LastAction = "";

        static readonly Color AddColor = new Color(0.435f, 0.659f, 0.863f);    // theme accent #6FA8DC
        static readonly Color RemoveColor = new Color(0.878f, 0.725f, 0.416f); // theme warning #E0B96A

        static bool stroking;
        static int strokeGroup;
        static int strokeCount;
        static Vector3 lastDab;
        static byte[] strokeBefore;
        static double lastRefresh;
        static List<Vector2> occupied;

        static Brushes()
        {
            SceneView.duringSceneGui += OnSceneGui;
            Undo.undoRedoPerformed += RefreshAll;
        }

        public static void RefreshAll()
        {
            foreach (var s in TerraForgeFind.All<TerraForgeScene>())
            {
                s.RefreshGroundColor();
                var p = s.GetComponent<TerraForgePlants>();
                if (p != null) p.MarkChanged();
            }
            if (WeatherBridge.Installed)
                WeatherBridge.Refresh(WeatherBridge.FindInScene());
            SceneView.RepaintAll();
        }

        static void OnSceneGui(SceneView view)
        {
            if (Settings.active == BrushKind.None || Settings.active == BrushKind.Sculpt || Scene == null || Scene.terrain == null)
                return; // the ground shape brush has its own handler (SculptBrush)
            Event e = Event.current;
            int id = GUIUtility.GetControlID(FocusType.Passive);
            if (e.type == EventType.Layout)
                HandleUtility.AddDefaultControl(id);
            if (e.alt)
                return;

            Ray ray = HandleUtility.GUIPointToWorldRay(e.mousePosition);
            if (!RayToGround(ray, out Vector3 hitU))
                return;
            Vector3 hitTF = TerraForgeSpace.FromUnity(hitU);
            bool removing = e.shift;

            if (e.type == EventType.Repaint)
                DrawPreview(hitTF, removing);
            if (e.type == EventType.MouseMove)
                view.Repaint();

            if (e.type == EventType.MouseDown && e.button == 0)
            {
                BeginStroke(removing);
                Dab(hitTF, removing);
                lastDab = hitTF;
                e.Use();
            }
            else if (e.type == EventType.MouseDrag && e.button == 0 && stroking)
            {
                if (Vector3.Distance(lastDab, hitTF) > Settings.radius * 0.35f)
                {
                    Dab(hitTF, removing);
                    lastDab = hitTF;
                }
                e.Use();
            }
            else if ((e.type == EventType.MouseUp && e.button == 0) || (stroking && e.type == EventType.MouseLeaveWindow))
            {
                if (stroking)
                    EndStroke(removing);
                e.Use();
            }
        }

        // ---------- ground hit ----------

        public static bool RayToGround(Ray ray, out Vector3 hit)
        {
            hit = default;
            var col = Scene.terrain.GetComponent<TerrainCollider>();
            if (col != null && col.Raycast(ray, out RaycastHit rh, 10000f))
            {
                hit = rh.point;
                return true;
            }
            // March along the ray when there is no collider.
            float step = Mathf.Max(Scene.spacing * 0.5f, 0.25f);
            Vector3 prev = ray.origin;
            for (float d = step; d < 5000f; d += step)
            {
                Vector3 p = ray.GetPoint(d);
                if (p.y <= Scene.terrain.SampleHeight(p) + Scene.terrain.transform.position.y)
                {
                    for (int i = 0; i < 12; i++)
                    {
                        Vector3 m = (prev + p) * 0.5f;
                        if (m.y <= Scene.terrain.SampleHeight(m) + Scene.terrain.transform.position.y) p = m; else prev = m;
                    }
                    hit = p;
                    Vector3 tf = TerraForgeSpace.FromUnity(p);
                    return Scene.ContainsTF(tf.x, tf.z);
                }
                prev = p;
            }
            return false;
        }

        // ---------- preview ----------

        static void DrawPreview(Vector3 c, bool removing)
        {
            Color col = removing ? RemoveColor : AddColor;
            Handles.color = col;
            var ring = new Vector3[49];
            for (int i = 0; i <= 48; i++)
            {
                float a = i / 48f * Mathf.PI * 2f;
                float x = c.x + Mathf.Cos(a) * Settings.radius, z = c.z + Mathf.Sin(a) * Settings.radius;
                ring[i] = TerraForgeSpace.ToUnity(new Vector3(x, Scene.GroundHeight(x, z) + 0.1f, z));
            }
            Handles.DrawAAPolyLine(3f, ring);

            string text = PreviewText(c, removing);
            Vector3 labelAt = TerraForgeSpace.ToUnity(new Vector3(c.x, Scene.GroundHeight(c.x, c.z) + 1f, c.z));
            var style = new GUIStyle(EditorStyles.helpBox) { fontSize = 13, richText = false };
            Handles.Label(labelAt, text, style);
        }

        static string PreviewText(Vector3 c, bool removing)
        {
            switch (Settings.active)
            {
                case BrushKind.Objects:
                {
                    string asset = CurrentAsset();
                    if (asset == null) return "Pick an object in the TerraForge window first.";
                    if (removing)
                    {
                        int n = ObjectsInCircle(c).Count();
                        return $"Removes {n} {Plural(n, Settings.eraseEveryKind ? "object" : NameOf(asset))}. You can undo this.";
                    }
                    var spots = PlanObjects(c, AllOccupied(), asset);
                    foreach (var s in spots)
                        Handles.DotHandleCap(0, TerraForgeSpace.ToUnity(new Vector3(s.x, Scene.GroundHeight(s.x, s.y) + 0.2f, s.y)), Quaternion.identity, HandleUtility.GetHandleSize(Scene.transform.position) * 0.01f, EventType.Repaint);
                    return $"Adds {spots.Count} {Plural(spots.Count, NameOf(asset))}. Shift: remove. You can undo this.";
                }
                case BrushKind.Plants:
                {
                    var plants = Scene.GetComponent<TerraForgePlants>();
                    if (plants == null || plants.kinds.Count == 0) return "This scene has no plants to paint.";
                    var kind = plants.kinds[Mathf.Clamp(Settings.plantIndex, 0, plants.kinds.Count - 1)];
                    return removing
                        ? $"Thins out {kind.asset.Replace('_', ' ')}. You can undo this."
                        : $"Grows {kind.asset.Replace('_', ' ')} up to {Settings.fillTo * 100f:0}% cover. Shift: thin out. You can undo this.";
                }
                case BrushKind.GroundPaint:
                {
                    if (Scene.layers.Count == 0) return "This ground has no paint layers.";
                    var layer = Scene.layers[Mathf.Clamp(Settings.layerIndex, 0, Scene.layers.Count - 1)];
                    return removing
                        ? $"Takes away {layer.name}. You can undo this."
                        : $"Paints {layer.name}. Shift: take it away. You can undo this.";
                }
            }
            return "";
        }

        // ---------- strokes ----------

        static void BeginStroke(bool removing)
        {
            stroking = true;
            strokeCount = 0;
            Undo.IncrementCurrentGroup();
            strokeGroup = Undo.GetCurrentGroup();
            occupied = AllOccupied();
            strokeBefore = null;
            if (Settings.active == BrushKind.Plants)
            {
                var plants = Scene.GetComponent<TerraForgePlants>();
                if (plants != null && plants.kinds.Count > 0)
                    strokeBefore = (byte[])CurrentPlant(plants).coverage.Clone();
            }
            else if (Settings.active == BrushKind.GroundPaint && Scene.layers.Count > 0)
                strokeBefore = AllWeights();
        }

        static void EndStroke(bool removing)
        {
            stroking = false;
            string name = "";
            switch (Settings.active)
            {
                case BrushKind.Objects:
                {
                    string asset = NameOf(CurrentAsset() ?? "object");
                    name = removing ? $"Remove {strokeCount} {Plural(strokeCount, Settings.eraseEveryKind ? "object" : asset)}"
                                    : $"Spread {strokeCount} {Plural(strokeCount, asset)}";
                    break;
                }
                case BrushKind.Plants:
                {
                    var plants = Scene.GetComponent<TerraForgePlants>();
                    if (plants == null || strokeBefore == null) break;
                    PlantKind kind = CurrentPlant(plants);
                    // Put the old data back for one moment, so Unity's undo stores it, then the new data.
                    byte[] after = kind.coverage;
                    kind.coverage = strokeBefore;
                    name = (removing ? "Thin out " : "Paint ") + kind.asset;
                    Undo.RegisterCompleteObjectUndo(plants, name);
                    kind.coverage = after;
                    EditorUtility.SetDirty(plants);
                    plants.MarkChanged();
                    break;
                }
                case BrushKind.GroundPaint:
                {
                    if (strokeBefore == null) break;
                    byte[] after = AllWeights();
                    SetAllWeights(strokeBefore);
                    var layer = Scene.layers[Mathf.Clamp(Settings.layerIndex, 0, Scene.layers.Count - 1)];
                    name = (removing ? "Take away " : "Paint ") + layer.name;
                    Undo.RegisterCompleteObjectUndo(Scene, name);
                    SetAllWeights(after);
                    EditorUtility.SetDirty(Scene);
                    Scene.RefreshGroundColor();
                    break;
                }
            }
            Undo.CollapseUndoOperations(strokeGroup);
            if (name.Length > 0)
            {
                Undo.SetCurrentGroupName(name);
                LastAction = name + ". You can undo this.";
            }
            strokeBefore = null;
        }

        static void Dab(Vector3 c, bool removing)
        {
            switch (Settings.active)
            {
                case BrushKind.Objects: DabObjects(c, removing); break;
                case BrushKind.Plants: DabPlants(c, removing); break;
                case BrushKind.GroundPaint: DabGround(c, removing); break;
            }
        }

        // ---------- objects ----------

        public static string CurrentAsset()
        {
            if (Scene == null || Scene.assets.Count == 0) return null;
            return Scene.assets[Mathf.Clamp(Settings.assetIndex, 0, Scene.assets.Count - 1)].id;
        }

        static string NameOf(string assetId)
        {
            AssetInfo a = Scene != null ? Scene.FindAsset(assetId) : null;
            return (a != null && !string.IsNullOrEmpty(a.name) ? a.name : assetId).ToLowerInvariant();
        }

        static string Plural(int n, string noun) =>
            n == 1 || noun.EndsWith("s") ? noun : noun.EndsWith("sh") || noun.EndsWith("ch") ? noun + "es" : noun + "s";

        static List<Vector2> AllOccupied() =>
            SaveBack.Objects(Scene).Select(o =>
            {
                Vector3 tf = TerraForgeSpace.FromUnity(o.transform.position);
                return new Vector2(tf.x, tf.z);
            }).ToList();

        static IEnumerable<TerraForgeObject> ObjectsInCircle(Vector3 c)
        {
            string asset = CurrentAsset();
            float r2 = Settings.radius * Settings.radius;
            foreach (var o in SaveBack.Objects(Scene))
            {
                Vector3 tf = TerraForgeSpace.FromUnity(o.transform.position);
                if ((tf.x - c.x) * (tf.x - c.x) + (tf.z - c.z) * (tf.z - c.z) > r2) continue;
                if (Settings.eraseEveryKind || o.asset == asset)
                    yield return o;
            }
        }

        /// <summary>Where a click would add objects. The same centre always gives the same answer, so the preview is exact.</summary>
        static List<Vector2> PlanObjects(Vector3 c, List<Vector2> taken, string asset)
        {
            var result = new List<Vector2>();
            float r = Settings.radius;
            float wanted = Settings.perHundred / 100f * Mathf.PI * r * r;
            int already = ObjectsInCircleOf(c, asset);
            int need = Mathf.Max(0, Mathf.RoundToInt(wanted) - already);
            var rng = new System.Random(Mathf.RoundToInt(c.x * 2f) * 73856093 ^ Mathf.RoundToInt(c.z * 2f) * 19349663);
            float gap2 = Settings.gap * Settings.gap;
            for (int tries = 0; result.Count < need && tries < need * 10 + 10; tries++)
            {
                float a = (float)rng.NextDouble() * Mathf.PI * 2f;
                float d = Mathf.Sqrt((float)rng.NextDouble()) * r;
                var p = new Vector2(c.x + Mathf.Cos(a) * d, c.z + Mathf.Sin(a) * d);
                if (!Scene.ContainsTF(p.x, p.y)) continue;
                bool clear = true;
                foreach (var q in taken)
                    if ((q - p).sqrMagnitude < gap2) { clear = false; break; }
                if (clear)
                    foreach (var q in result)
                        if ((q - p).sqrMagnitude < gap2) { clear = false; break; }
                if (clear) result.Add(p);
            }
            return result;
        }

        static int ObjectsInCircleOf(Vector3 c, string asset)
        {
            float r2 = Settings.radius * Settings.radius;
            int n = 0;
            foreach (var o in SaveBack.Objects(Scene))
            {
                if (o.asset != asset) continue;
                Vector3 tf = TerraForgeSpace.FromUnity(o.transform.position);
                if ((tf.x - c.x) * (tf.x - c.x) + (tf.z - c.z) * (tf.z - c.z) <= r2) n++;
            }
            return n;
        }

        static void DabObjects(Vector3 c, bool removing)
        {
            string asset = CurrentAsset();
            if (asset == null) return;
            if (removing)
            {
                foreach (var o in ObjectsInCircle(c).ToList())
                {
                    Undo.DestroyObjectImmediate(o.gameObject);
                    strokeCount++;
                }
                return;
            }
            var prefabs = SceneImporter.PrefabsFor(Scene);
            var rng = new System.Random(Mathf.RoundToInt(c.x * 7f) ^ Mathf.RoundToInt(c.z * 13f) << 8);
            foreach (var p in PlanObjects(c, occupied, asset))
            {
                var info = new ObjectInfo
                {
                    id = Scene.NextObjectId(),
                    asset = asset,
                    x = p.x,
                    z = p.y,
                    yaw = Settings.randomTurn ? (float)rng.NextDouble() * 360f : 0f,
                    scale = PickSize(rng),
                    slope_follow = Settings.lean,
                };
                SceneImporter.MakeObject(Scene, info, null, prefabs);
                occupied.Add(p);
                strokeCount++;
            }
            EditorUtility.SetDirty(Scene);
        }

        static float PickSize(System.Random rng)
        {
            float lo = Mathf.Min(Settings.minSize, Settings.maxSize), hi = Mathf.Max(Settings.minSize, Settings.maxSize);
            switch (Settings.sizeMode)
            {
                case SizeMode.RandomSize:
                    return Mathf.Lerp(lo, hi, (float)rng.NextDouble());
                case SizeMode.MostlyUsualSize:
                {
                    // Most near the usual size, a few bigger or smaller, never past the limits.
                    double u1 = 1.0 - rng.NextDouble(), u2 = rng.NextDouble();
                    float normal = (float)(System.Math.Sqrt(-2.0 * System.Math.Log(u1)) * System.Math.Cos(2.0 * System.Math.PI * u2));
                    return Mathf.Clamp(Settings.usualSize + normal * (hi - lo) / 6f, lo, hi);
                }
                default:
                    return Settings.usualSize;
            }
        }

        // ---------- plants ----------

        static PlantKind CurrentPlant(TerraForgePlants plants) =>
            plants.kinds[Mathf.Clamp(Settings.plantIndex, 0, plants.kinds.Count - 1)];

        static void DabPlants(Vector3 c, bool removing)
        {
            var plants = Scene.GetComponent<TerraForgePlants>();
            if (plants == null || plants.kinds.Count == 0) return;
            byte[] cov = CurrentPlant(plants).coverage;
            float cell = plants.cellSize, r = Settings.radius;
            int x0 = Mathf.Max(0, Mathf.FloorToInt((c.x - r) / cell)), x1 = Mathf.Min(plants.cellsX - 1, Mathf.FloorToInt((c.x + r) / cell));
            int z0 = Mathf.Max(0, Mathf.FloorToInt((c.z - r) / cell)), z1 = Mathf.Min(plants.cellsZ - 1, Mathf.FloorToInt((c.z + r) / cell));
            for (int cz = z0; cz <= z1; cz++)
                for (int cx = x0; cx <= x1; cx++)
                {
                    float dx = (cx + 0.5f) * cell - c.x, dz = (cz + 0.5f) * cell - c.z;
                    float fall = Falloff(Mathf.Sqrt(dx * dx + dz * dz) / r);
                    if (fall <= 0f) continue;
                    int at = cz * plants.cellsX + cx;
                    float v = cov[at] / 255f;
                    float target = removing ? 0f : Settings.fillTo;
                    if (!removing && v >= target) continue;
                    v = Mathf.MoveTowards(v, target, Settings.strength * fall * 0.5f);
                    cov[at] = (byte)Mathf.RoundToInt(Mathf.Clamp01(v) * 255f);
                }
            Throttled(() => plants.MarkChanged());
        }

        // ---------- ground paint ----------

        static byte[] AllWeights()
        {
            int n = Scene.pointsX * Scene.pointsZ;
            var all = new byte[n * Scene.layers.Count];
            for (int i = 0; i < Scene.layers.Count; i++)
                System.Buffer.BlockCopy(Scene.layers[i].weights, 0, all, i * n, n);
            return all;
        }

        static void SetAllWeights(byte[] all)
        {
            int n = Scene.pointsX * Scene.pointsZ;
            for (int i = 0; i < Scene.layers.Count; i++)
            {
                var w = new byte[n];
                System.Buffer.BlockCopy(all, i * n, w, 0, n);
                Scene.layers[i].weights = w;
            }
        }

        static void DabGround(Vector3 c, bool removing)
        {
            if (Scene.layers.Count == 0) return;
            int li = Mathf.Clamp(Settings.layerIndex, 0, Scene.layers.Count - 1);
            float s = Scene.spacing, r = Settings.radius;
            int x0 = Mathf.Max(0, Mathf.FloorToInt((c.x - r) / s)), x1 = Mathf.Min(Scene.pointsX - 1, Mathf.CeilToInt((c.x + r) / s));
            int z0 = Mathf.Max(0, Mathf.FloorToInt((c.z - r) / s)), z1 = Mathf.Min(Scene.pointsZ - 1, Mathf.CeilToInt((c.z + r) / s));
            for (int k = z0; k <= z1; k++)
                for (int i = x0; i <= x1; i++)
                {
                    float dx = i * s - c.x, dz = k * s - c.z;
                    float fall = Falloff(Mathf.Sqrt(dx * dx + dz * dz) / r);
                    if (fall <= 0f) continue;
                    int at = k * Scene.pointsX + i;
                    float amount = Settings.strength * fall * 0.5f;
                    // Weights are shares of 255: raise (or lower) this layer and scale the others to fill the rest.
                    float mine = Scene.layers[li].weights[at] / 255f;
                    float others = 0f;
                    for (int j = 0; j < Scene.layers.Count; j++)
                        if (j != li) others += Scene.layers[j].weights[at] / 255f;
                    float total = mine + others;
                    if (total <= 0f) { mine = 0f; total = 1f; others = 0f; }
                    mine /= total; others /= total;
                    float newMine = Mathf.Clamp01(mine + (removing ? -amount : amount));
                    float scale = others > 0f ? (1f - newMine) / others : 0f;
                    for (int j = 0; j < Scene.layers.Count; j++)
                    {
                        byte[] w = Scene.layers[j].weights;
                        float v = j == li ? newMine : (others > 0f ? w[at] / 255f / total * scale : (removing ? (1f - newMine) / (Scene.layers.Count - 1) : 0f));
                        w[at] = (byte)Mathf.RoundToInt(Mathf.Clamp01(v) * 255f);
                    }
                }
            Throttled(() => Scene.RefreshGroundColor());
        }

        static float Falloff(float t) => t >= 1f ? 0f : 1f - t * t * (3f - 2f * t);

        static void Throttled(System.Action refresh)
        {
            if (EditorApplication.timeSinceStartup - lastRefresh < 0.08) return;
            lastRefresh = EditorApplication.timeSinceStartup;
            refresh();
            SceneView.RepaintAll();
        }
    }
}
