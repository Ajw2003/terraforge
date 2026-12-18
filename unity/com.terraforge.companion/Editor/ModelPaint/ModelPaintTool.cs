using UnityEditor;
using UnityEditor.SceneManagement;
using UnityEngine;

namespace TerraForge.EditorTools
{
    /// <summary>
    /// The model paint brush in the Scene view. Left mouse paints on the model being painted,
    /// Shift does the opposite (erase, or hide on a mask), [ and ] change the size, Esc puts the
    /// brush down. Ctrl+Z and Ctrl+Y take strokes back and put them back.
    /// </summary>
    [InitializeOnLoad]
    public static class ModelPaintTool
    {
        static bool stroking;
        static Vector3 lastDab;
        public static string LastAction = "";

        static ModelPaintTool()
        {
            SceneView.duringSceneGui += OnSceneGui;
            EditorApplication.update += Tick;
            Undo.undoRedoPerformed += () => { if (ModelPainting.Current != null) ModelPainting.Current.UndoMoved(); };
            AssemblyReloadEvents.beforeAssemblyReload += Keep;
            EditorApplication.playModeStateChanged += s => { if (s == PlayModeStateChange.ExitingEditMode) { Keep(); ModelPainting.Current?.Stop(); } };
            EditorSceneManager.sceneClosing += (scene, removing) => Keep();
            EditorApplication.quitting += Keep;
        }

        static void Keep()
        {
            if (ModelPainting.Current != null) ModelPainting.Current.KeepWork();
        }

        static void Tick()
        {
            var p = ModelPainting.Current;
            if (p == null) return;
            if (p.target == null || p.renderer == null)
            {
                p.Stop();
                return;
            }
            p.Flush();
        }

        static void Say(string text)
        {
            LastAction = text;
        }

        static void OnSceneGui(SceneView view)
        {
            var p = ModelPainting.Current;
            if (p == null || p.target == null || !PaintBrush.On) return;
            if (Brushes.Settings.active != BrushKind.None)
            {
                PaintBrush.On = false;
                return;
            }
            Event e = Event.current;

            if (PaintBrush.Tool == ModelBrushTool.Project)
            {
                if (e.type == EventType.Repaint) DrawPicture(view);
                return;
            }

            int id = GUIUtility.GetControlID(FocusType.Passive);
            if (e.type == EventType.Layout) HandleUtility.AddDefaultControl(id);
            if (e.type == EventType.KeyDown)
            {
                if (e.keyCode == KeyCode.Escape)
                {
                    PaintBrush.On = false;
                    Say("Brush put down. Press Paint in the Scene view on the TerraForge window to pick it up again.");
                    e.Use();
                    return;
                }
                if (e.keyCode == KeyCode.LeftBracket || e.keyCode == KeyCode.RightBracket)
                {
                    PaintBrush.Radius = Mathf.Clamp(PaintBrush.Radius * (e.keyCode == KeyCode.RightBracket ? 1.15f : 1f / 1.15f), 0.002f, 5f);
                    PaintBrush.Save();
                    e.Use();
                    view.Repaint();
                    return;
                }
            }
            if (e.alt) return;
            bool hit = p.Raycast(HandleUtility.GUIPointToWorldRay(e.mousePosition), out Vector3 local, out Vector3 world, out Vector3 normal);
            if (e.type == EventType.MouseMove) view.Repaint();
            if (hit && e.type == EventType.Repaint)
            {
                bool opposite = e.shift;
                bool erase = (PaintBrush.Tool == ModelBrushTool.Erase) != opposite;
                Color ring = erase ? new Color(1f, 0.45f, 0.35f) : new Color(1f, 1f, 1f);
                Handles.color = ring;
                Handles.DrawWireDisc(world, normal, PaintBrush.Radius);
                Handles.color = new Color(ring.r, ring.g, ring.b, 0.35f);
                Handles.DrawWireDisc(world, normal, PaintBrush.Radius * Mathf.Max(PaintBrush.Hardness, 0.05f));
                if (PaintBrush.Mirror)
                {
                    Vector3 m = p.target.transform.TransformPoint(new Vector3(-local.x, local.y, local.z));
                    Handles.color = new Color(ring.r, ring.g, ring.b, 0.5f);
                    Handles.DrawWireDisc(m, Vector3.Reflect(normal, p.target.transform.right), PaintBrush.Radius);
                }
            }

            if (e.type == EventType.MouseDown && e.button == 0)
            {
                string why = p.CannotPaint();
                if (why != null)
                {
                    Say(why);
                    e.Use();
                    return;
                }
                if (!hit) return;
                stroking = true;
                p.BeginStroke(e.shift ? "Erase stroke" : "Paint stroke");
                p.Dab(local, view.camera, e.shift);
                lastDab = local;
                e.Use();
            }
            else if (e.type == EventType.MouseDrag && e.button == 0 && stroking)
            {
                if (hit)
                {
                    Vector3 s = p.target.transform.lossyScale;
                    float scale = Mathf.Max(Mathf.Abs(s.x), Mathf.Max(Mathf.Abs(s.y), Mathf.Abs(s.z)));
                    if (scale < 1e-6f) scale = 1f;
                    float step = Mathf.Max(PaintBrush.Radius * Mathf.Max(PaintBrush.Spacing, 0.03f), 1e-4f) / scale;
                    float dist = Vector3.Distance(lastDab, local);
                    if (dist > PaintBrush.Radius * 6f / scale)
                    {
                        lastDab = local;
                        p.Dab(local, view.camera, e.shift);
                    }
                    else
                    {
                        int guard = 0;
                        while (dist >= step && guard++ < 200)
                        {
                            lastDab = Vector3.MoveTowards(lastDab, local, step);
                            p.Dab(lastDab, view.camera, e.shift);
                            dist = Vector3.Distance(lastDab, local);
                        }
                    }
                }
                e.Use();
            }
            else if ((e.type == EventType.MouseUp && e.button == 0) || (stroking && e.type == EventType.MouseLeaveWindow))
            {
                if (stroking)
                {
                    stroking = false;
                    p.EndStroke();
                    Say("");
                }
                if (e.type == EventType.MouseUp) e.Use();
            }
        }

        /// <summary>Shows where Project a picture will lay the picture, over the Scene view.</summary>
        static void DrawPicture(SceneView view)
        {
            Texture2D pic = PaintBrush.Picture;
            if (pic == null) return;
            Rect r = view.camera.pixelRect;
            float ppp = EditorGUIUtility.pixelsPerPoint;
            float w = r.width / ppp, h = r.height / ppp;
            float ph = PaintBrush.PictureSize * h;
            float pw = ph * pic.width / Mathf.Max(1f, pic.height);
            var centre = new Vector2(PaintBrush.PictureX * w, (1f - PaintBrush.PictureY) * h);
            Handles.BeginGUI();
            Matrix4x4 was = GUI.matrix;
            GUIUtility.RotateAroundPivot(PaintBrush.PictureTurn, centre);
            Color c = GUI.color;
            GUI.color = new Color(1f, 1f, 1f, 0.5f);
            GUI.DrawTexture(new Rect(centre.x - pw * 0.5f, centre.y - ph * 0.5f, pw, ph), pic, ScaleMode.StretchToFill, true);
            GUI.color = c;
            GUI.matrix = was;
            Handles.EndGUI();
        }
    }
}
