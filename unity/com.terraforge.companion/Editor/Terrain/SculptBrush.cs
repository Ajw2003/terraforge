using UnityEditor;
using UnityEngine;

namespace TerraForge.EditorTools
{
    /// <summary>
    /// The ground shape brush in the Scene view: Raise, Lower, Smooth, Flatten, Ramp and Erode,
    /// like TerraForge's Sculpt ground. Left mouse sculpts, Shift does the opposite (Raise and
    /// Lower), Esc stops. Each stroke is one step in Unity's undo list. It shapes the TerraForge
    /// scene's Unity terrain, so Save back writes the new ground to TerraForge.
    /// </summary>
    [InitializeOnLoad]
    public static class SculptBrush
    {
        public static SculptMode Mode = (SculptMode)EditorPrefs.GetInt("TerraForge.Sculpt.Mode", 0);
        public static SculptFalloff Falloff = (SculptFalloff)EditorPrefs.GetInt("TerraForge.Sculpt.Falloff", 0);
        public static float Radius = EditorPrefs.GetFloat("TerraForge.Sculpt.Radius", 12f);
        public static float Strength = EditorPrefs.GetFloat("TerraForge.Sculpt.Strength", 10f);
        public static readonly ErosionSettings Erosion = ErosionSettings.Load();

        /// <summary>Where a ramp starts (terrain-local x, height, z), once the first click is in.</summary>
        public static Vector3? RampStart;

        static bool stroking, opposite;
        static Vector2 strokeAt;
        static float flattenTo;
        static double lastTime;
        static int clipped;

        public static bool On => Brushes.Settings.active == BrushKind.Sculpt;
        static Terrain Ground => Brushes.Scene != null ? Brushes.Scene.terrain : null;

        static SculptBrush()
        {
            SceneView.duringSceneGui += OnSceneGui;
            EditorApplication.update += Tick;
        }

        public static void Save()
        {
            EditorPrefs.SetInt("TerraForge.Sculpt.Mode", (int)Mode);
            EditorPrefs.SetInt("TerraForge.Sculpt.Falloff", (int)Falloff);
            EditorPrefs.SetFloat("TerraForge.Sculpt.Radius", Radius);
            EditorPrefs.SetFloat("TerraForge.Sculpt.Strength", Strength);
            Erosion.Save();
        }

        public static void SetMode(SculptMode mode)
        {
            if (mode != SculptMode.Ramp) CancelRamp();
            Mode = mode;
            Save();
            SceneView.RepaintAll();
        }

        public static void CancelRamp()
        {
            if (RampStart != null)
            {
                RampStart = null;
                Brushes.LastAction = "Ramp cancelled. Nothing changed.";
            }
        }

        static void OnSceneGui(SceneView view)
        {
            Terrain t = Ground;
            if (!On || t == null) return;
            Event e = Event.current;
            int id = GUIUtility.GetControlID(FocusType.Passive);
            if (e.type == EventType.Layout) HandleUtility.AddDefaultControl(id);
            if (e.type == EventType.KeyDown && e.keyCode == KeyCode.Escape)
            {
                if (RampStart != null) CancelRamp();
                else Brushes.Settings.active = BrushKind.None;
                e.Use();
                return;
            }
            if (e.alt) return;
            if (!Hit(t, HandleUtility.GUIPointToWorldRay(e.mousePosition), out Vector3 world)) return;
            Vector3 local = world - t.transform.position;
            var c = new Vector2(local.x, local.z);

            if (e.type == EventType.Repaint) DrawRing(t, world, e.shift);
            if (e.type == EventType.MouseMove) view.Repaint();

            if (Mode == SculptMode.Ramp)
            {
                if (e.type == EventType.MouseDown && e.button == 0)
                {
                    if (RampStart == null)
                    {
                        RampStart = local;
                        Brushes.LastAction = "Ramp start set. Now click where it ends. Esc cancels.";
                    }
                    else
                    {
                        BuildRamp(t, RampStart.Value, local);
                        RampStart = null;
                    }
                    e.Use();
                }
                return;
            }

            if (e.type == EventType.MouseDown && e.button == 0)
            {
                BeginStroke(t, c, e.shift);
                e.Use();
            }
            else if (e.type == EventType.MouseDrag && e.button == 0 && stroking)
            {
                strokeAt = c;
                e.Use();
            }
            else if ((e.type == EventType.MouseUp && e.button == 0) || (stroking && e.type == EventType.MouseLeaveWindow))
            {
                if (stroking) EndStroke(t);
                e.Use();
            }
        }

        static bool Hit(Terrain t, Ray ray, out Vector3 world)
        {
            world = default;
            var col = t.GetComponent<TerrainCollider>();
            if (col != null && col.Raycast(ray, out RaycastHit rh, 100000f))
            {
                world = rh.point;
                return true;
            }
            float step = Mathf.Max(HeightGrid.Spacing(t.terrainData) * 0.5f, 0.25f);
            Vector3 prev = ray.origin;
            for (float d = step; d < 20000f; d += step)
            {
                Vector3 p = ray.GetPoint(d);
                if (p.y <= t.SampleHeight(p) + t.transform.position.y)
                {
                    for (int i = 0; i < 12; i++)
                    {
                        Vector3 m = (prev + p) * 0.5f;
                        if (m.y <= t.SampleHeight(m) + t.transform.position.y) p = m; else prev = m;
                    }
                    Vector3 l = p - t.transform.position;
                    Vector3 size = t.terrainData.size;
                    world = p;
                    return l.x >= 0f && l.z >= 0f && l.x <= size.x && l.z <= size.z;
                }
                prev = p;
            }
            return false;
        }

        static void DrawRing(Terrain t, Vector3 centre, bool shift)
        {
            bool undoing = shift && (Mode == SculptMode.Raise || Mode == SculptMode.Lower);
            Handles.color = undoing ? new Color(0.878f, 0.725f, 0.416f) : new Color(0.435f, 0.659f, 0.863f);
            var ring = new Vector3[65];
            for (int i = 0; i <= 64; i++)
            {
                float a = i / 64f * Mathf.PI * 2f;
                var p = new Vector3(centre.x + Mathf.Cos(a) * Radius, 0f, centre.z + Mathf.Sin(a) * Radius);
                p.y = t.SampleHeight(p) + t.transform.position.y + 0.1f;
                ring[i] = p;
            }
            Handles.DrawAAPolyLine(3f, ring);
            if (RampStart != null)
            {
                Vector3 s = RampStart.Value + t.transform.position;
                Handles.DrawAAPolyLine(4f, s + Vector3.up * 0.2f, centre + Vector3.up * 0.2f);
                Handles.SphereHandleCap(0, s, Quaternion.identity, HandleUtility.GetHandleSize(s) * 0.12f, EventType.Repaint);
            }
            string text;
            if (Mode == SculptMode.Ramp)
                text = RampStart == null ? "Ramp, step 1 of 2: click where it starts." : "Ramp, step 2 of 2: click where it ends. Esc cancels.";
            else
            {
                SculptMode m = Mode;
                if (shift && m == SculptMode.Raise) m = SculptMode.Lower;
                else if (shift && m == SculptMode.Lower) m = SculptMode.Raise;
                text = SculptWords.Help(m) + (Mode == SculptMode.Raise || Mode == SculptMode.Lower ? " Shift: the opposite." : "") + " You can undo this.";
            }
            var style = new GUIStyle(EditorStyles.helpBox) { fontSize = 13, richText = false };
            Handles.Label(centre + Vector3.up * 1.5f, text, style);
        }

        static void BeginStroke(Terrain t, Vector2 c, bool shift)
        {
            stroking = true;
            opposite = shift;
            strokeAt = c;
            clipped = 0;
            lastTime = EditorApplication.timeSinceStartup;
            Undo.IncrementCurrentGroup();
            Undo.RegisterCompleteObjectUndo(t.terrainData, SculptWords.History(Mode));
            flattenTo = t.terrainData.GetInterpolatedHeight(c.x / t.terrainData.size.x, c.y / t.terrainData.size.z);
            Apply(t, 1f / 30f);
        }

        static void Tick()
        {
            if (!stroking) return;
            Terrain t = Ground;
            if (t == null || !On) { stroking = false; return; }
            double now = EditorApplication.timeSinceStartup;
            float dt = (float)(now - lastTime);
            if (dt < 1f / 60f) return;
            lastTime = now;
            Apply(t, Mathf.Min(dt, 0.1f));
            SceneView.RepaintAll();
        }

        static void Apply(Terrain t, float dt)
        {
            TerrainData data = t.terrainData;
            SculptMode m = Mode;
            if (opposite && m == SculptMode.Raise) m = SculptMode.Lower;
            else if (opposite && m == SculptMode.Lower) m = SculptMode.Raise;
            int margin = m == SculptMode.Erode ? HeightGrid.ErodeReach(Erosion, HeightGrid.Spacing(data)) : 2;
            HeightGrid g = HeightGrid.Read(data, strokeAt, Radius, margin);
            bool changed = m == SculptMode.Erode
                ? g.ErodeCircle(strokeAt, Radius, Mathf.Min(Strength * 0.1f * dt, 1f), Erosion, Falloff)
                : g.Brush(m, Falloff, strokeAt, Radius, Strength, dt, flattenTo);
            if (changed) clipped += g.Write(data, true);
        }

        static void EndStroke(Terrain t)
        {
            stroking = false;
            t.ApplyDelayedHeightmapModification();
            EditorUtility.SetDirty(t.terrainData);
            string name = SculptWords.History(Mode);
            if (opposite && Mode == SculptMode.Raise) name = SculptWords.History(SculptMode.Lower);
            else if (opposite && Mode == SculptMode.Lower) name = SculptWords.History(SculptMode.Raise);
            Undo.SetCurrentGroupName(name);
            Brushes.LastAction = clipped > 0
                ? $"{name}. Some ground reached the top or bottom of the terrain's height range: use Make room on the Ground shape page. You can undo this."
                : $"{name}. You can undo this.";
            Brushes.RefreshAll();
        }

        static void BuildRamp(Terrain t, Vector3 start, Vector3 end)
        {
            TerrainData data = t.terrainData;
            var a = new Vector2(start.x, start.z);
            var b = new Vector2(end.x, end.z);
            float reach = Vector2.Distance(a, b) * 0.5f + Radius;
            HeightGrid g = HeightGrid.Read(data, (a + b) * 0.5f, reach, 2);
            Undo.RegisterCompleteObjectUndo(data, "Build a ramp");
            int n = g.Ramp(start, end, Radius, Falloff);
            if (n == 0)
            {
                Brushes.LastAction = "The ramp's ends are in the same place, so nothing changed.";
                return;
            }
            int over = g.Write(data, false);
            EditorUtility.SetDirty(data);
            Undo.SetCurrentGroupName("Build a ramp");
            float slope = Mathf.Atan2(Mathf.Abs(end.y - start.y), Mathf.Max(Vector2.Distance(a, b), 1e-4f)) * Mathf.Rad2Deg;
            Brushes.LastAction = $"Built a ramp {Vector2.Distance(a, b):0.#} m long, sloping {slope:0}°."
                + (over > 0 ? " Some of it reached the terrain's height limit." : "") + " You can undo this.";
            Brushes.RefreshAll();
        }
    }
}
