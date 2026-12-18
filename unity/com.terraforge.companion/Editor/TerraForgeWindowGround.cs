using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using UnityEditor;
using UnityEngine;
using UnityEngine.UIElements;

namespace TerraForge.EditorTools
{
    /// <summary>
    /// The Ground shape page: TerraForge's Sculpt ground and the Terrain panel's whole-ground
    /// tools (new flat or hilly ground, erode whole ground, heightmap files), working on the
    /// TerraForge scene's Unity terrain so Save back takes the new shape to TerraForge.
    /// </summary>
    public partial class TerraForgeWindow
    {
        static float HillHeight
        {
            get => EditorPrefs.GetFloat("TerraForge.HillHeight", 30f);
            set => EditorPrefs.SetFloat("TerraForge.HillHeight", value);
        }
        static float HeightOfWhite
        {
            get => EditorPrefs.GetFloat("TerraForge.HeightOfWhite", 100f);
            set => EditorPrefs.SetFloat("TerraForge.HeightOfWhite", value);
        }
        static bool RawIsMac
        {
            get => EditorPrefs.GetBool("TerraForge.RawMac", false);
            set => EditorPrefs.SetBool("TerraForge.RawMac", value);
        }

        string GroundSignature()
        {
            var scene = CurrentScene();
            if (scene == null) return "none";
            if (scene.terrain == null) return "noterrain|" + scene.GetHashCode();
            return scene.GetHashCode() + "|" + scene.terrain.terrainData.heightmapResolution;
        }

        VisualElement GroundPage()
        {
            var p = TfUi.Pal;
            var page = new VisualElement();
            TerraForgeScene scene = CurrentScene();
            if (scene == null || scene.terrain == null)
            {
                var card = TfUi.Card();
                card.Add(TfUi.Text(scene == null ? "This Unity scene has no TerraForge scene yet." : "This TerraForge scene has no ground.", TfUi.BodySize, p.text));
                card.Add(TfUi.Hint("The ground comes from a TerraForge export, or from the sample scene that comes with this package. Save back needs that export folder, so new ground starts from one."));
                card.Add(TfUi.Space(8));
                var row = TfUi.Row();
                TfUi.Add(row,
                    TfUi.Button("Import the sample scene", "Copies the sample into Assets and imports it into the open scene. You can undo this.", () => status = ImportSampleScene(), TfButtonStyle.Primary, TfIcon.Terrain),
                    TfUi.Button("Go to Import and save", "The page that brings a TerraForge export into Unity.", () => GoTo(Page.Scene), TfButtonStyle.Normal, TfIcon.Import));
                card.Add(row);
                page.Add(card);
                return page;
            }
            Brushes.Scene = scene;
            Terrain terrain = scene.terrain;
            TerrainData data = terrain.terrainData;

            var facts = TfUi.Hint("");
            void UpdateFacts()
            {
                if (terrain == null) return;
                var all = HeightGrid.ReadAll(data);
                all.Range(out float lo, out float hi);
                float y = terrain.transform.position.y;
                facts.text = $"{data.heightmapResolution} x {data.heightmapResolution} points, {data.size.x:0.#} x {data.size.z:0.#} m. "
                    + $"Ground from {lo + y:0.#} to {hi + y:0.#} m; room from {y:0.#} to {y + data.size.y:0.#} m.";
            }
            UpdateFacts();
            page.Add(facts);
            page.Add(TfUi.Space(8));

            // ---- the brush: what you need now ----
            var brush = TfUi.Card();
            var toggle = TfUi.Button("Shape the ground", "Turns the brush on or off. While it is on, clicks in the Scene view shape the ground instead of selecting.", () =>
            {
                bool on = !SculptBrush.On;
                Brushes.Scene = CurrentScene();
                Brushes.Settings.active = on ? BrushKind.Sculpt : BrushKind.None;
                if (!on) SculptBrush.CancelRamp();
                status = on ? $"Ground shape brush on: {SculptWords.Label(SculptBrush.Mode)}." : "Brush stopped.";
                if (on && SceneView.lastActiveSceneView != null) SceneView.lastActiveSceneView.Focus();
                SceneView.RepaintAll();
            }, TfButtonStyle.Primary, TfIcon.Brush);
            toggle.style.minHeight = 32f;
            brush.Add(toggle);
            brush.Add(TfUi.Space(8));

            var tiles = new VisualElement { style = { flexDirection = FlexDirection.Row, flexWrap = Wrap.Wrap } };
            var tileButtons = new Dictionary<SculptMode, Button>();
            foreach (SculptMode mode in Enum.GetValues(typeof(SculptMode)))
            {
                var m = mode;
                var b = TfUi.Button(SculptWords.Label(m), SculptWords.Help(m), () =>
                {
                    SculptBrush.SetMode(m);
                    if (!SculptBrush.On)
                    {
                        Brushes.Scene = CurrentScene();
                        Brushes.Settings.active = BrushKind.Sculpt;
                    }
                    status = $"Ground shape brush: {SculptWords.Label(m)}.";
                });
                b.style.width = new Length(31, LengthUnit.Percent);
                b.style.flexGrow = 1;
                b.style.minHeight = 30f;
                TfUi.Margin(b, 0, 6, 6, 0);
                tileButtons[m] = b;
                tiles.Add(b);
            }
            brush.Add(tiles);
            var help = TfUi.Text("", TfUi.BodySize, p.text);
            help.style.unityFontStyleAndWeight = FontStyle.Italic;
            brush.Add(help);
            var step = TfUi.Hint("");
            brush.Add(step);
            brush.Add(TfUi.Space(6));
            var sizeSlider = TfUi.Slider("Size (m)", "Width of the circle, from its centre to its edge, in metres. For Ramp, half the ramp's width.", 1f, 128f, SculptBrush.Radius, v => { SculptBrush.Radius = v; SculptBrush.Save(); });
            brush.Add(sizeSlider);
            var strengthSlider = TfUi.Slider("Strength", "How fast the ground changes while you hold the mouse button.", 0.5f, 40f, SculptBrush.Strength, v => { SculptBrush.Strength = v; SculptBrush.Save(); });
            brush.Add(strengthSlider);
            var falloffs = Enum.GetNames(typeof(SculptFalloff)).ToList();
            brush.Add(TfUi.Choice("Edge", "How the brush fades from its middle to its edge: Soft eases out, Linear fades evenly, Hard keeps full strength to the edge.",
                falloffs, (int)SculptBrush.Falloff, i => { SculptBrush.Falloff = (SculptFalloff)i; SculptBrush.Save(); }));
            page.Add(brush);

            bool shownOn = !SculptBrush.On;
            SculptMode shownMode = (SculptMode)(-1);
            bool shownRamp = SculptBrush.RampStart == null;
            void Sync()
            {
                bool on = SculptBrush.On;
                if (on != shownOn)
                {
                    shownOn = on;
                    TfUi.SetLabel(toggle, on ? "Shape the ground: on (Esc stops)" : "Shape the ground: off");
                }
                bool rampWaiting = SculptBrush.RampStart != null;
                if (SculptBrush.Mode != shownMode || rampWaiting != shownRamp)
                {
                    shownMode = SculptBrush.Mode;
                    shownRamp = rampWaiting;
                    foreach (var pair in tileButtons)
                    {
                        bool sel = pair.Key == shownMode;
                        TfUi.Border(pair.Value, sel ? p.accent : p.border, sel ? 2f : 1f);
                    }
                    help.text = SculptWords.Help(shownMode);
                    if (shownMode == SculptMode.Raise || shownMode == SculptMode.Lower) step.text = "Hold Shift to do the opposite.";
                    else if (shownMode == SculptMode.Ramp) step.text = rampWaiting ? "Step 2 of 2: click where the ramp ends. Esc cancels." : "Step 1 of 2: click where the ramp starts. Size sets how wide the ramp is.";
                    else if (shownMode == SculptMode.Erode) step.text = "The erosion settings are in the section below.";
                    else step.text = "";
                    strengthSlider.SetEnabled(shownMode != SculptMode.Ramp);
                }
            }
            Sync();
            page.schedule.Execute(Sync).Every(200);

            page.Add(TfUi.Space(6));

            // ---- erosion settings ----
            var e = SculptBrush.Erosion;
            var erosion = new TfSection("ground", "erosion", TfKind.World, "Erosion settings",
                () => $"Rain {e.rain:0.##}, channels {e.channelWidth:0.#} m, soften {e.soften:0.##}");
            void Saved() { SculptBrush.Save(); erosion.Refresh(); }
            var erosionBody = new VisualElement();
            void FillErosion()
            {
                erosionBody.Clear();
                erosionBody.Add(TfUi.Hint("Used by the Erode brush and by Erode whole ground."));
                erosionBody.Add(TfUi.Slider("Rain", "How much rain falls. More rain cuts deeper channels. 1 is normal.", 0.1f, 8f, e.rain, v => { e.rain = v; Saved(); }));
                erosionBody.Add(TfUi.Slider("Channel width (m)", "How wide each rain channel is. Wider channels look softer.", 0.5f, 20f, e.channelWidth, v => { e.channelWidth = v; Saved(); }));
                erosionBody.Add(TfUi.Slider("Soften after", "Smooths the ground a little after the rain. 0 keeps every detail.", 0f, 1f, e.soften, v => { e.soften = v; Saved(); }));
                erosionBody.Add(TfUi.Toggle("Remove spikes", "Pulls lone points, and ridges or cracks only one point wide, back in line with their neighbours, so the lighting stays smooth.", e.removeSpikes, v => { e.removeSpikes = v; Saved(); }));
                erosionBody.Add(TfUi.Slider("Digging", "How fast running water picks up soil.", 0f, 1f, e.digging, v => { e.digging = v; Saved(); }));
                erosionBody.Add(TfUi.Slider("Soil settling", "How fast water lets soil drop when it slows down. Higher builds bigger fans of soil.", 0f, 1f, e.settling, v => { e.settling = v; Saved(); }));
                erosionBody.Add(TfUi.Slider("Soil carried", "How much soil fast water can carry before it has to drop some.", 0.5f, 32f, e.carry, v => { e.carry = v; Saved(); }));
                erosionBody.Add(TfUi.Slider("Straight channels", "How much water keeps going the same way. Higher makes straighter channels.", 0f, 0.95f, e.straightness, v => { e.straightness = v; Saved(); }));
                erosionBody.Add(TfUi.Slider("Drying", "How fast the water dries up. Higher makes shorter channels.", 0f, 0.5f, e.drying, v => { e.drying = v; Saved(); }));
                erosionBody.Add(TfUi.SliderInt("Water travel (steps)", "How far each rain drop can run before it stops, in steps of about one point.", 5, 200, e.dropSteps, v => { e.dropSteps = v; Saved(); }));
                erosionBody.Add(TfUi.Slider("Crumble slopes steeper than (°)", "Loose soil slides off slopes steeper than this angle.", 10f, 80f, e.crumbleAngle, v => { e.crumbleAngle = v; Saved(); }));
                erosionBody.Add(TfUi.SliderInt("Pattern number", "The same number gives the same rain pattern every time.", 1, 999, e.seed, v => { e.seed = v; Saved(); }));
                var reset = TfUi.Button("Reset erosion settings", "Puts every erosion setting back to its starting value.", () =>
                {
                    JsonUtility.FromJsonOverwrite(JsonUtility.ToJson(new ErosionSettings()), e);
                    Saved();
                    FillErosion();
                }, TfButtonStyle.Quiet);
                reset.style.alignSelf = Align.FlexStart;
                reset.style.marginTop = 4f;
                erosionBody.Add(reset);
            }
            FillErosion();
            erosion.Body.Add(erosionBody);
            page.Add(erosion);

            // ---- whole ground ----
            var whole = new TfSection("ground", "whole", TfKind.Shape, "Whole ground",
                () => $"New flat or hilly ground, erode it all, make room. Hills {HillHeight:0} m");
            whole.Body.Add(TfUi.Hint("These change all of the ground at once and keep its size, so paint layers and plants still line up. Edit > Undo takes each one back."));
            whole.Body.Add(TfUi.Slider("Hill height (m)", "About how tall the tallest hills of New hilly ground are.", 2f, 200f, HillHeight, v => { HillHeight = v; whole.Refresh(); }));
            var wholeRow = new VisualElement { style = { flexDirection = FlexDirection.Row, flexWrap = Wrap.Wrap, marginTop = 4f } };
            void WholeButton(string label, string tip, Action act, TfIcon icon)
            {
                var b = TfUi.Button(label, tip, () => { act(); UpdateFacts(); }, TfButtonStyle.Normal, icon);
                TfUi.Margin(b, 0, 6, 6, 0);
                wholeRow.Add(b);
            }
            WholeButton("New flat ground", "Replaces the ground with flat ground 1 m high. You can undo this.", () =>
            {
                var g = HeightGrid.ReadAll(data);
                for (int i = 0; i < g.h.Length; i++) g.h[i] = 1f;
                status = ReplaceGround(scene, g, "Make new flat ground");
            }, TfIcon.Terrain);
            WholeButton("New hilly ground", "Replaces the ground with fresh hills. You can undo this.", () =>
            {
                var g = HeightGrid.ReadAll(data);
                for (int i = 0; i < g.h.Length; i++) g.h[i] = 1f;
                g.AddHills((uint)(EditorApplication.timeSinceStartup * 1000.0), HillHeight);
                status = ReplaceGround(scene, g, "Make new hilly ground");
            }, TfIcon.Terrain);
            WholeButton("Erode whole ground", "Runs rain over all of the ground, with the erosion settings above. You can undo this.", () =>
            {
                var g = HeightGrid.ReadAll(data);
                float y = terrain.transform.position.y;
                EditorUtility.DisplayProgressBar("TerraForge", "Running rain over the whole ground…", 0.5f);
                HeightGrid.ErosionReport report;
                try { report = g.ErodeAll(SculptBrush.Erosion); }
                finally { EditorUtility.ClearProgressBar(); }
                for (int i = 0; i < g.h.Length; i++) g.h[i] += y;
                string done = ReplaceGround(scene, g, "Erode whole ground");
                status = $"Ran {report.drops:N0} rain drops over the ground"
                    + (report.spikesFixed > 0 ? $" and smoothed {report.spikesFixed:N0} spikes" : "") + ". " + done;
            }, TfIcon.World);
            WholeButton("Make room", "Gives the ground room above and below it, so you can raise and dig further. The ground itself stays the same.", () =>
            {
                var g = HeightGrid.ReadAll(data);
                float y = terrain.transform.position.y;
                for (int i = 0; i < g.h.Length; i++) g.h[i] += y;
                status = ReplaceGround(scene, g, "Make room for the ground");
            }, TfIcon.Amount);
            WholeButton("Put objects on the ground", "Moves every TerraForge object up or down so it sits on the ground again, after the ground changed under it. You can undo this.", () =>
                status = PutObjectsOnGround(scene), TfIcon.Tree);
            whole.Body.Add(wholeRow);
            page.Add(whole);

            // ---- heightmap files ----
            var files = new TfSection("ground", "files", TfKind.Files, "Heightmap files",
                () => $"White is {HeightOfWhite:0.#} m; RAW byte order {(RawIsMac ? "Mac" : "Windows")}");
            files.Body.Add(TfUi.Hint("A heightmap is a greyscale picture of the ground: black is low, white is high. A file of another size is fitted to this ground."));
            files.Body.Add(TfUi.Slider("Height of white (m)", "When importing, the brightest value becomes this height. In Unity this is Terrain Height.", 1f, 2000f, HeightOfWhite, v => { HeightOfWhite = v; files.Refresh(); }));
            files.Body.Add(TfUi.Choice("RAW byte order", "How 16-bit RAW files store each number. Use Windows unless the file came from a Mac setting.",
                new List<string> { "Windows", "Mac" }, RawIsMac ? 1 : 0, i => { RawIsMac = i == 1; files.Refresh(); }));
            var fileRow = TfUi.Row();
            TfUi.Add(fileRow,
                TfUi.Button("Import heightmap…", "Reads 16-bit RAW (.raw, .r16) and 8 or 16-bit PNG. You can undo this.", () =>
                {
                    string path = EditorUtility.OpenFilePanelWithFilters("Import a heightmap", "", new[] { "Heightmap", "raw,r16,png", "All files", "*" });
                    if (string.IsNullOrEmpty(path)) return;
                    status = ImportHeightmap(scene, path);
                    UpdateFacts();
                }, TfButtonStyle.Normal, TfIcon.Import),
                TfUi.Button("Save heightmap…", "Writes the ground as a 16-bit RAW file (Windows byte order), the same kind Unity's Terrain Import Raw reads.", () =>
                {
                    string path = EditorUtility.SaveFilePanel("Save the heightmap", "", "ground", "raw");
                    if (string.IsNullOrEmpty(path)) return;
                    status = SaveHeightmap(terrain, path);
                }, TfButtonStyle.Normal, TfIcon.Files));
            files.Body.Add(fileRow);
            page.Add(files);

            // ---- Unity's own tools ----
            var own = new TfSection("ground", "unity", TfKind.More, "Unity's own terrain tools", () => "Stamp, Set height, Holes and more");
            own.Body.Add(TfUi.Text("Unity's Terrain has more brushes, like Stamp, Set Height and Paint Holes. Select the ground, then pick a tool at the top of the Inspector. "
                + "Its changes are kept too, and Save back takes them to TerraForge. Ground colours stay on the Ground paint page.", TfUi.BodySize, p.text2));
            var select = TfUi.Button("Select the ground", "Selects the TerraForge ground, so the Inspector shows Unity's terrain tools.", () =>
            {
                Brushes.Settings.active = BrushKind.None;
                Selection.activeGameObject = terrain.gameObject;
                EditorGUIUtility.PingObject(terrain.gameObject);
            }, TfButtonStyle.Quiet, TfIcon.Terrain);
            select.style.alignSelf = Align.FlexStart;
            select.style.marginTop = 6f;
            own.Body.Add(select);
            page.Add(own);
            return page;
        }

        /// <summary>
        /// Puts new heights (world metres, one per point of the terrain's heightmap) into the
        /// ground, moving and resizing its height range so there is room above and below, as the
        /// importer does. One undo step.
        /// </summary>
        static string ReplaceGround(TerraForgeScene scene, HeightGrid world, string label)
        {
            Terrain terrain = scene.terrain;
            TerrainData data = terrain.terrainData;
            world.Range(out float lo, out float hi);
            float range = Mathf.Max(hi - lo, 1f);
            float bottom = lo - range * 0.25f - 5f;
            float height = range * 1.5f + 10f;
            Undo.RegisterCompleteObjectUndo(new UnityEngine.Object[] { data, terrain.transform }, label);
            Vector3 pos = terrain.transform.position;
            terrain.transform.position = new Vector3(pos.x, bottom, pos.z);
            Vector3 size = data.size;
            data.size = new Vector3(size.x, height, size.z);
            for (int i = 0; i < world.h.Length; i++) world.h[i] -= bottom;
            world.Write(data, false);
            EditorUtility.SetDirty(data);
            Undo.SetCurrentGroupName(label);
            Brushes.RefreshAll();
            return label + " done. You can undo this.";
        }

        static string PutObjectsOnGround(TerraForgeScene scene)
        {
            Terrain t = scene.terrain;
            var objects = scene.GetComponentsInChildren<TerraForgeObject>();
            if (objects.Length == 0) return "This scene has no TerraForge objects to move.";
            Undo.RecordObjects(objects.Select(o => (UnityEngine.Object)o.transform).ToArray(), "Put objects on the ground");
            int moved = 0;
            foreach (var o in objects)
            {
                Vector3 at = o.transform.position;
                float ground = t.SampleHeight(at) + t.transform.position.y;
                if (Mathf.Abs(ground - at.y) > 0.001f)
                {
                    o.transform.position = new Vector3(at.x, ground, at.z);
                    moved++;
                }
            }
            return moved == 0 ? "Every object already sits on the ground." : $"Moved {moved} {(moved == 1 ? "object" : "objects")} onto the ground. You can undo this.";
        }

        string ImportHeightmap(TerraForgeScene scene, string path)
        {
            int w, d;
            float[] values; // 0..1, row 0 = Unity z 0
            try
            {
                if (path.EndsWith(".png", StringComparison.OrdinalIgnoreCase))
                {
                    var tex = new Texture2D(2, 2, TextureFormat.RGBA32, false, true);
                    try
                    {
                        if (!tex.LoadImage(File.ReadAllBytes(path))) return $"{Path.GetFileName(path)} is not a picture Unity can read.";
                        w = tex.width; d = tex.height;
                        Color[] px = tex.GetPixels();
                        values = new float[w * d];
                        // A picture's first row is its top; the heightmap's first row is the near edge (z = 0), as in a RAW file.
                        for (int z = 0; z < d; z++)
                            for (int x = 0; x < w; x++)
                                values[z * w + x] = px[(d - 1 - z) * w + x].r;
                    }
                    finally { DestroyImmediate(tex); }
                }
                else
                {
                    byte[] bytes = File.ReadAllBytes(path);
                    int n = bytes.Length / 2;
                    int side = Mathf.RoundToInt(Mathf.Sqrt(n));
                    if (side * side != n || side < 2) return $"{Path.GetFileName(path)} is not a square 16-bit RAW heightmap.";
                    w = d = side;
                    values = new float[n];
                    bool mac = RawIsMac;
                    for (int i = 0; i < n; i++)
                    {
                        int v = mac ? (bytes[2 * i] << 8) | bytes[2 * i + 1] : bytes[2 * i] | (bytes[2 * i + 1] << 8);
                        values[i] = v / 65535f;
                    }
                }
            }
            catch (IOException ex)
            {
                return $"Couldn't read {Path.GetFileName(path)}: {ex.Message}";
            }

            var g = HeightGrid.ReadAll(scene.terrain.terrainData);
            float white = HeightOfWhite;
            for (int z = 0; z < g.depth; z++)
                for (int x = 0; x < g.width; x++)
                {
                    float fx = x / (float)(g.width - 1) * (w - 1), fz = z / (float)(g.depth - 1) * (d - 1);
                    int x0 = Mathf.Min((int)fx, w - 2), z0 = Mathf.Min((int)fz, d - 2);
                    float tx = fx - x0, tz = fz - z0;
                    float a = values[z0 * w + x0], b = values[z0 * w + x0 + 1], c = values[(z0 + 1) * w + x0], e = values[(z0 + 1) * w + x0 + 1];
                    float v = Mathf.Lerp(Mathf.Lerp(a, b, tx), Mathf.Lerp(c, e, tx), tz);
                    g.Set(x, z, v * white);
                }
            string done = ReplaceGround(scene, g, "Import heightmap");
            string fitted = w != g.width || d != g.depth ? $" It was {w} x {d} points, fitted to this ground's {g.width} x {g.depth}." : "";
            return $"Imported {Path.GetFileName(path)}.{fitted} {done}";
        }

        static string SaveHeightmap(Terrain terrain, string path)
        {
            TerrainData data = terrain.terrainData;
            int res = data.heightmapResolution;
            float[,] n = data.GetHeights(0, 0, res, res);
            var bytes = new byte[res * res * 2];
            for (int z = 0; z < res; z++)
                for (int x = 0; x < res; x++)
                {
                    int v = Mathf.Clamp(Mathf.RoundToInt(n[z, x] * 65535f), 0, 65535);
                    int i = (z * res + x) * 2;
                    bytes[i] = (byte)(v & 0xff);
                    bytes[i + 1] = (byte)(v >> 8);
                }
            try { File.WriteAllBytes(path, bytes); }
            catch (IOException ex) { return $"Couldn't save {Path.GetFileName(path)}: {ex.Message}"; }
            return $"Saved {Path.GetFileName(path)}: {res} x {res} points, white is {data.size.y:0.#} m.";
        }
    }
}
