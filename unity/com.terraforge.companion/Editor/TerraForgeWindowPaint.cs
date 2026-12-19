using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using UnityEditor;
using UnityEditor.UIElements;
using UnityEngine;
using UnityEngine.UIElements;

namespace TerraForge.EditorTools
{
    /// <summary>
    /// The Paint and Scatter pages (Objects, Plants, Ground paint), rebuilt in UI Toolkit with the
    /// app's brush settings: paint kinds, slope and height limits, layer management, auto paint.
    /// </summary>
    public partial class TerraForgeWindow
    {
        const int MaxLayers = 16;

        // ---------- shared ----------

        VisualElement NoSceneCard(string what)
        {
            var p = TfUi.Pal;
            var card = TfUi.Card();
            card.Add(TfUi.Text("This Unity scene has no TerraForge scene yet.", TfUi.BodySize, p.text));
            card.Add(TfUi.Hint(what + " come from a TerraForge export, or from the sample scene that comes with this package."));
            card.Add(TfUi.Space(8));
            var row = TfUi.Row();
            TfUi.Add(row,
                TfUi.Button("Import the sample scene", "Copies the sample into Assets and imports it into the open scene. You can undo this.", () => status = ImportSampleScene(), TfButtonStyle.Primary, TfIcon.Terrain),
                TfUi.Button("Go to Import and save", "The page that brings a TerraForge export into Unity.", () => GoTo(Page.Scene), TfButtonStyle.Normal, TfIcon.Import));
            card.Add(row);
            return card;
        }

        /// <summary>The big on/off button for a brush, kept in step with the Scene view (Esc stops it).</summary>
        Button BrushButton(VisualElement page, BrushKind kind, string label, string tip)
        {
            Button b = null;
            b = TfUi.Button(label, tip, () =>
            {
                bool on = Brushes.Settings.active != kind;
                Brushes.Scene = CurrentScene();
                Brushes.Settings.active = on ? kind : BrushKind.None;
                status = on ? $"{label}: brush on." : "Brush stopped.";
                if (on && SceneView.lastActiveSceneView != null) SceneView.lastActiveSceneView.Focus();
                SceneView.RepaintAll();
            }, TfButtonStyle.Primary, TfIcon.Brush);
            b.style.minHeight = 32f;
            bool shown = Brushes.Settings.active != kind;
            void Sync()
            {
                bool on = Brushes.Settings.active == kind;
                if (on == shown) return;
                shown = on;
                TfUi.SetLabel(b, on ? label + ": on (Esc stops)" : label + ": off");
            }
            Sync();
            page.schedule.Execute(Sync).Every(200);
            return b;
        }

        static void SaveBrush() => Brushes.Settings.Save();

        /// <summary>Shows or hides a control.</summary>
        static void Visible(VisualElement e, bool on) => e.style.display = on ? DisplayStyle.Flex : DisplayStyle.None;

        // ---------- Objects ----------

        string ObjectsSignature()
        {
            var scene = CurrentScene();
            if (scene == null) return "none";
            return scene.GetHashCode() + "|" + scene.assets.Count + "|" + scene.materials.Count(m => m.material != null);
        }

        VisualElement ObjectsPageNative()
        {
            var p = TfUi.Pal;
            var page = new VisualElement();
            TerraForgeScene scene = CurrentScene();
            if (scene == null) { page.Add(NoSceneCard("Objects")); return page; }
            Brushes.Scene = scene;
            var s = Brushes.Settings;

            if (scene.assets.Count == 0)
            {
                page.Add(TfUi.Notice("This export lists no objects to place. In TerraForge, add models to the scene's library and export again.", TfNotice.Info));
                return page;
            }

            var count = TfUi.Hint("");
            void Count() => count.text = $"Objects in the scene: {SaveBack.Objects(scene).Count():N0}. Move, turn or resize any of them with Unity's own tools.";
            Count();
            page.Add(count);
            page.Add(TfUi.Space(8));

            var brush = TfUi.Card();
            brush.Add(BrushButton(page, BrushKind.Objects, "Spread objects", "Turns the brush on or off. While it is on, clicks in the Scene view place objects instead of selecting. Shift removes."));
            brush.Add(TfUi.Space(8));
            var names = scene.assets.Select(a => string.IsNullOrEmpty(a.name) ? a.id : a.name).ToList();
            brush.Add(TfUi.Choice("Object", "Which object the brush places.", names, s.assetIndex, i => { s.assetIndex = i; SaveBrush(); }));
            brush.Add(TfUi.Slider("Brush size (m)", "Distance from the centre of the circle to its edge, in metres.", 0.5f, 100f, s.radius, v => { s.radius = v; SaveBrush(); }));
            brush.Add(TfUi.Slider("Objects per 100 m²", "How many of this object a fully brushed area gets, per 100 square metres (a 10 by 10 m patch).", 0.05f, 50f, s.perHundred, v => { s.perHundred = v; SaveBrush(); }));
            brush.Add(TfUi.Slider("Smallest gap (m)", "No two objects are placed closer than this, in metres.", 0f, 20f, s.gap, v => { s.gap = v; SaveBrush(); }));
            var usual = TfUi.Slider("Usual size (×)", "Size as a multiple of the object's own size. 1 = as made.", 0.05f, 5f, s.usualSize, v => { s.usualSize = v; SaveBrush(); });
            var smallest = TfUi.Slider("Smallest size (×)", "Smallest size, as a multiple of the object's own size.", 0.05f, 5f, s.minSize, v => { s.minSize = v; SaveBrush(); });
            var largest = TfUi.Slider("Largest size (×)", "Largest size, as a multiple of the object's own size.", 0.05f, 5f, s.maxSize, v => { s.maxSize = v; SaveBrush(); });
            void SizeRows()
            {
                Visible(usual, s.sizeMode != SizeMode.RandomSize);
                Visible(smallest, s.sizeMode != SizeMode.SameSize);
                Visible(largest, s.sizeMode != SizeMode.SameSize);
            }
            brush.Add(TfUi.Choice("Size", "Same size: all the usual size. Random size: any size between smallest and largest, equally likely. Mostly usual size: most near the usual size, a few bigger or smaller, never past the limits.",
                new List<string> { "Same size", "Random size", "Mostly usual size" }, (int)s.sizeMode, i => { s.sizeMode = (SizeMode)i; SaveBrush(); SizeRows(); }));
            brush.Add(usual);
            brush.Add(smallest);
            brush.Add(largest);
            SizeRows();
            brush.Add(TfUi.Hint("Click or drag in the Scene view to place. Hold Shift to remove."));
            page.Add(brush);
            page.Add(TfUi.Space(6));

            var more = new TfSection("objects", "more", TfKind.Shape, "More settings",
                () => $"Steepest {s.objectMaxSlope:0}°, sink {s.sink:0.##} m, lean {s.lean:0.##}");
            more.Body.Add(TfUi.Toggle("Random turn", "Turns each new object to a random direction.", s.randomTurn, v => { s.randomTurn = v; SaveBrush(); }));
            more.Body.Add(TfUi.Slider("Lean with slope", "0 = stands straight up, 1 = leans fully with the ground.", 0f, 1f, s.lean, v => { s.lean = v; SaveBrush(); more.Refresh(); }));
            more.Body.Add(TfUi.Slider("Steepest ground (°)", "Objects are not placed on ground steeper than this. 0° is flat, 90° is a wall, so 90 places them anywhere.", 0f, 90f, s.objectMaxSlope, v => { s.objectMaxSlope = v; SaveBrush(); more.Refresh(); }));
            more.Body.Add(TfUi.Slider("Sink into the ground (m)", "How far new objects sit below the ground, so rocks and stumps look bedded in rather than resting on top.", 0f, 5f, s.sink, v => { s.sink = v; SaveBrush(); more.Refresh(); }));
            more.Body.Add(TfUi.Toggle("Shift removes every kind", "Off: Shift + drag removes only the chosen object. On: it removes every object under the brush.", s.eraseEveryKind, v => { s.eraseEveryKind = v; SaveBrush(); }));
            page.Add(more);

            var tools = new TfSection("objects", "tools", TfKind.Shape, "After you change the ground", () => "Put objects back on the ground");
            tools.Body.Add(TfUi.Hint("When the ground shape changes, objects can float or sink. These set them back on the ground."));
            var toolRow = TfUi.Row();
            TfUi.Add(toolRow,
                TfUi.Button("Put selected objects on the ground", "Drops each selected TerraForge object onto the ground. You can undo this.", () =>
                {
                    var picked = Selection.gameObjects.Select(g => g.GetComponent<TerraForgeObject>()).Where(o => o != null).ToList();
                    status = PutOnGround(scene, picked, "Put objects on the ground");
                }),
                TfUi.Button("Put every object on the ground", "Drops every TerraForge object in this scene onto the ground. You can undo this.", () =>
                {
                    status = PutObjectsOnGround(scene);
                }, TfButtonStyle.Quiet));
            tools.Body.Add(toolRow);
            page.Add(tools);

            page.Add(MaterialsSection(scene));
            page.Add(PhysicsSection(scene));
            page.schedule.Execute(Count).Every(1000);
            return page;
        }

        static string PutOnGround(TerraForgeScene scene, List<TerraForgeObject> objects, string name)
        {
            if (objects.Count == 0) return "No TerraForge objects are selected. Click some in the Scene view or the Hierarchy first.";
            Undo.IncrementCurrentGroup();
            int group = Undo.GetCurrentGroup();
            foreach (var o in objects)
            {
                Undo.RecordObject(o.transform, name);
                ObjectInfo info = o.ToInfo(scene);
                info.ground_offset = 0f;
                o.Apply(info, scene);
            }
            Undo.CollapseUndoOperations(group);
            Undo.SetCurrentGroupName(name);
            return $"Put {objects.Count:N0} objects on the ground. You can undo this.";
        }

        VisualElement MaterialsSection(TerraForgeScene scene)
        {
            var used = scene.materials.Where(m => m.material != null).ToList();
            var section = new TfSection("objects", "materials", TfKind.Look, "Materials from TerraForge",
                () => used.Count == 0 ? "None used yet" : $"{used.Count} in use");
            foreach (var m in used)
                section.Body.Add(TfUi.Hint($"{AssetLabel(scene, m.asset)}: {m.material.name}"));
            if (used.Count > 0) section.Body.Add(TfUi.Space(6));
            var result = new VisualElement();
            section.Body.Add(TfUi.Button("Check materials in an objects export…", "Pick the objects.json that TerraForge's Export objects for Unity made. Lists which objects get which material. Changes nothing.", () =>
            {
                string picked = EditorUtility.OpenFilePanel("objects.json from TerraForge", "", "json");
                if (string.IsNullOrEmpty(picked)) return;
                materialsFile = picked;
                materialMatches = MaterialImporter.FromObjectsExport(scene, picked, out materialsProblem);
                FillMaterials(scene, result);
            }, TfButtonStyle.Normal, TfIcon.Search));
            section.Body.Add(result);
            FillMaterials(scene, result);
            return section;
        }

        void FillMaterials(TerraForgeScene scene, VisualElement into)
        {
            into.Clear();
            if (materialMatches == null) return;
            var card = TfUi.Card();
            card.style.marginTop = 6f;
            if (materialsProblem != null)
                card.Add(TfUi.Notice("Problem: " + materialsProblem, TfNotice.Problem));
            else if (materialMatches.Count == 0)
                card.Add(TfUi.Text("No object in this export has a material.", TfUi.BodySize, TfUi.Pal.text));
            foreach (var m in materialMatches)
                card.Add(TfUi.CheckRow(m.matchedAsset != null, true, m.material.name,
                    m.matchedAsset != null ? $"On every {AssetLabel(scene, m.matchedAsset)}" : $"Left out: this scene has no \"{m.name}\""));
            card.Add(TfUi.Hint("You can undo this with Ctrl+Z."));
            var use = TfUi.Button("Use these materials", "Makes each Unity material from TerraForge's export and puts it on the objects listed above, and on new ones you spread later.", () =>
            {
                string baseFolder = Path.GetDirectoryName(materialsFile);
                int objects = 0, done = 0;
                foreach (var m in materialMatches.Where(m => m.matchedAsset != null))
                {
                    Material mat = MaterialImporter.Load(baseFolder, m.material);
                    if (mat == null) continue;
                    objects += MaterialImporter.Assign(scene, m.matchedAsset, mat);
                    done++;
                }
                status = done > 0
                    ? $"Used {done} TerraForge materials on {objects} objects. You can undo this."
                    : "No material could be made. The Notices list says why.";
                materialMatches = null;
                FillMaterials(scene, into);
            }, TfButtonStyle.Primary, TfIcon.Tick);
            use.SetEnabled(materialMatches.Any(m => m.matchedAsset != null));
            use.style.marginTop = 6f;
            use.style.alignSelf = Align.FlexStart;
            card.Add(use);
            into.Add(card);
        }

        VisualElement PhysicsSection(TerraForgeScene scene)
        {
            var section = new TfSection("objects", "physics", TfKind.Motion, "Physics from TerraForge",
                () => "Colliders and Rigidbodies");
            section.Body.Add(TfUi.Hint("TerraForge's Solid, Trigger zone and Moves settings become Unity colliders and Rigidbodies."));
            var result = new VisualElement();
            section.Body.Add(TfUi.Button("Check physics in an objects export…", "Pick the objects.json that TerraForge's Export objects for Unity made. Lists which objects get which collider. Changes nothing.", () =>
            {
                string picked = EditorUtility.OpenFilePanel("objects.json from TerraForge", "", "json");
                if (string.IsNullOrEmpty(picked)) return;
                physicsMatches = PhysicsImporter.FromObjectsExport(scene, picked, out physicsProblem);
                FillPhysics(scene, result);
            }, TfButtonStyle.Normal, TfIcon.Search));
            section.Body.Add(result);
            FillPhysics(scene, result);
            return section;
        }

        void FillPhysics(TerraForgeScene scene, VisualElement into)
        {
            into.Clear();
            if (physicsMatches == null) return;
            var card = TfUi.Card();
            card.style.marginTop = 6f;
            if (physicsProblem != null)
                card.Add(TfUi.Notice("Problem: " + physicsProblem, TfNotice.Problem));
            else if (physicsMatches.Count == 0)
                card.Add(TfUi.Text("No object in this export is solid or a trigger zone. An objects.json made before TerraForge had physics has none.", TfUi.BodySize, TfUi.Pal.text));
            foreach (var m in physicsMatches)
                card.Add(TfUi.CheckRow(m.matchedAsset != null, true, m.Summary(),
                    m.matchedAsset != null ? $"On every {AssetLabel(scene, m.matchedAsset)}" : $"Left out: this scene has no \"{m.name}\""));
            card.Add(TfUi.Hint("This replaces the colliders and Rigidbody those objects have now. You can undo it with Ctrl+Z."));
            var use = TfUi.Button("Use this physics", "Adds each object's collider, a Rigidbody for things that move, and its bounce and grip, to the objects listed above.", () =>
            {
                int group = Undo.GetCurrentGroup();
                int objects = 0;
                foreach (var m in physicsMatches.Where(m => m.matchedAsset != null))
                    objects += PhysicsImporter.Apply(scene, m);
                Undo.CollapseUndoOperations(group);
                Undo.SetCurrentGroupName("Use TerraForge physics");
                status = objects > 0
                    ? $"Gave {objects} objects their TerraForge physics. You can undo this."
                    : "No object in this scene matched.";
                physicsMatches = null;
                FillPhysics(scene, into);
            }, TfButtonStyle.Primary, TfIcon.Tick);
            use.SetEnabled(physicsMatches.Any(m => m.matchedAsset != null));
            use.style.marginTop = 6f;
            use.style.alignSelf = Align.FlexStart;
            card.Add(use);
            into.Add(card);
        }

        // ---------- Plants ----------

        string PlantsSignature()
        {
            var scene = CurrentScene();
            if (scene == null) return "none";
            var plants = scene.GetComponent<TerraForgePlants>();
            return scene.GetHashCode() + "|" + (plants == null ? -1 : plants.kinds.Count);
        }

        VisualElement PlantsPageNative()
        {
            var page = new VisualElement();
            TerraForgeScene scene = CurrentScene();
            if (scene == null) { page.Add(NoSceneCard("Plants")); return page; }
            Brushes.Scene = scene;
            var plants = scene.GetComponent<TerraForgePlants>();
            if (plants == null || plants.kinds.Count == 0)
            {
                page.Add(TfUi.Notice("This export has no plants to paint. In TerraForge, paint some plants and export again; Unity keeps every kind the export lists.", TfNotice.Info));
                return page;
            }
            var s = Brushes.Settings;

            var count = TfUi.Hint("");
            void Count() => count.text = $"Plants drawn: about {plants.PlantCount:N0}. Each kind is drawn by the GPU, so thousands cost little.";
            Count();
            page.Add(count);
            page.Add(TfUi.Space(8));

            var brush = TfUi.Card();
            brush.Add(BrushButton(page, BrushKind.Plants, "Paint plants", "Turns the brush on or off. While it is on, clicks in the Scene view paint plants instead of selecting. Shift thins them out."));
            brush.Add(TfUi.Space(8));
            var names = plants.kinds.Select(k => PlantLabel(k.asset)).ToList();
            var kindBox = new VisualElement();
            TfSection kindSection = null;
            Action fillKind = null;
            brush.Add(TfUi.Choice("Plant", "Which plant the brush paints.", names, s.plantIndex, i => { s.plantIndex = i; SaveBrush(); fillKind?.Invoke(); kindSection?.Refresh(); }));
            brush.Add(TfUi.Slider("Brush size (m)", "Distance from the centre of the circle to its edge, in metres.", 0.5f, 100f, s.radius, v => { s.radius = v; SaveBrush(); }));
            brush.Add(TfUi.Slider("Strength", "How fast the brush adds or thins plants: 0.1 = gently, 1 = at once.", 0.05f, 1f, s.strength, v => { s.strength = v; SaveBrush(); }));
            brush.Add(TfUi.Slider("Thickness (%)", "The brush stops adding when the ground is this covered. 100% is the plant at full thickness.", 5f, 100f, s.fillTo * 100f, v => { s.fillTo = v / 100f; SaveBrush(); }));
            brush.Add(TfUi.Slider("Leave bare ground steeper than (°)", "Slope is how steep the ground is: 0° is flat, 90° is a wall. Plants are not painted on steeper ground.", 5f, 90f, s.plantMaxSlope, v => { s.plantMaxSlope = v; SaveBrush(); }));
            brush.Add(TfUi.Hint("Click or drag in the Scene view to paint. Hold Shift to thin plants out."));
            page.Add(brush);
            page.Add(TfUi.Space(6));

            kindSection = new TfSection("plants", "kind", TfKind.Look, "This plant's settings",
                () => { var k = plants.kinds[Mathf.Clamp(s.plantIndex, 0, plants.kinds.Count - 1)]; return $"{PlantLabel(k.asset)}: {k.perSlot:0.#} per slot, {k.minScale:0.##}× to {k.maxScale:0.##}×"; });
            kindSection.Body.Add(kindBox);
            void FillKind()
            {
                kindBox.Clear();
                var kind = plants.kinds[Mathf.Clamp(s.plantIndex, 0, plants.kinds.Count - 1)];
                void Change(string what, Action apply)
                {
                    Undo.RecordObject(plants, "Change " + what);
                    apply();
                    EditorUtility.SetDirty(plants);
                    plants.MarkChanged();
                    kindSection.Refresh();
                    status = $"Changed {what} for {PlantLabel(kind.asset)}. You can undo this.";
                }
                kindBox.Add(TfUi.Hint($"These change every {PlantLabel(kind.asset)} already painted, and Save back sends them to TerraForge."));
                kindBox.Add(TfUi.Slider("Plants per slot", $"Plants in a fully covered slot. This plant uses {kind.slot:0.##} by {kind.slot:0.##} m slots.", 0.1f, 10f, kind.perSlot, v => Change("plants per slot", () => kind.perSlot = v)));
                kindBox.Add(TfUi.Slider("Scatter", "How far each plant moves from the middle of its slot. 0 lines them up in rows, 1 scatters them fully.", 0f, 1f, kind.jitter, v => Change("scatter", () => kind.jitter = v)));
                kindBox.Add(TfUi.Slider("Smallest size (×)", "Smallest plant, as a multiple of its own size.", 0.05f, 5f, kind.minScale, v => Change("smallest size", () => kind.minScale = v)));
                kindBox.Add(TfUi.Slider("Largest size (×)", "Largest plant, as a multiple of its own size.", 0.05f, 5f, kind.maxScale, v => Change("largest size", () => kind.maxScale = v)));
                kindBox.Add(TfUi.Slider("Wind it bends at (m/s)", "Wind speed at which the top leans half of its furthest. Higher is stiffer.", 0.5f, 60f, kind.stiffness, v => Change("stiffness", () => kind.stiffness = v)));
                kindBox.Add(TfUi.Slider("Fade distance (m)", "The plant shrinks away near this distance from the camera, as in TerraForge. 0 = never.", 0f, 2000f, kind.fadeDistance, v => Change("fade distance", () => kind.fadeDistance = v)));
                var clear = TfUi.Button($"Remove every {PlantLabel(kind.asset)}", "Clears this plant from all of the ground. You can undo this.", () =>
                {
                    Change("coverage", () => Array.Clear(kind.coverage, 0, kind.coverage.Length));
                    status = $"Removed every {PlantLabel(kind.asset)}. You can undo this.";
                }, TfButtonStyle.Quiet, TfIcon.Cross);
                clear.style.alignSelf = Align.FlexStart;
                clear.style.marginTop = 4f;
                kindBox.Add(clear);
            }
            fillKind = FillKind;
            FillKind();
            page.Add(kindSection);

            var drawing = new TfSection("plants", "drawing", TfKind.World, "Drawing in Unity",
                () => plants.drawDistance <= 0f ? "Drawn at every distance" : $"Drawn up to {plants.drawDistance:0} m");
            drawing.Body.Add(TfUi.Slider("Draw distance (m)", "Unity only: plants farther than this are not drawn. 0 = all, like TerraForge.", 0f, 5000f, plants.drawDistance, v =>
            {
                Undo.RecordObject(plants, "Change draw distance");
                plants.drawDistance = v;
                plants.MarkChanged();
                drawing.Refresh();
            }));
            page.Add(drawing);
            page.schedule.Execute(Count).Every(1000);
            return page;
        }

        // ---------- Ground paint ----------

        string GroundPaintSignature()
        {
            var scene = CurrentScene();
            if (scene == null) return "none";
            return scene.GetHashCode() + "|" + string.Join("/", scene.layers.Select(l => l.name));
        }

        static readonly string[] PaintKindHelp =
        {
            "Covers the ground with the layer.",
            "Takes the layer away; the other layers fill in.",
            "Mixes all layers with their neighbours, so hard edges fade.",
            "Paints the layer in natural-looking patches, not an even circle.",
            "Paints the layer in small spots, like gravel or flowers.",
        };

        VisualElement GroundPaintPageNative()
        {
            var p = TfUi.Pal;
            var page = new VisualElement();
            TerraForgeScene scene = CurrentScene();
            if (scene == null) { page.Add(NoSceneCard("Ground paint layers")); return page; }
            Brushes.Scene = scene;
            var s = Brushes.Settings;

            if (scene.layers.Count == 0)
            {
                var card = TfUi.Card();
                card.Add(TfUi.Text("This ground has no paint layers yet.", TfUi.BodySize, p.text));
                card.Add(TfUi.Hint("TerraForge's four starting layers are grass, dirt, rock and sand. Making them paints the ground by its slope, which you can then change with the brush. Save back sends the layers to TerraForge."));
                card.Add(TfUi.Space(8));
                var make = TfUi.Button("Make paint layers", "Adds Grass, Dirt, Rock and Sand and paints them by the shape of the ground. You can undo this.", () =>
                {
                    Undo.RegisterCompleteObjectUndo(scene, "Make paint layers");
                    int n = scene.pointsX * scene.pointsZ;
                    void Add(string name, byte r, byte g, byte b) => scene.layers.Add(new GroundLayer { name = name, color = ((Color)new Color32(r, g, b, 255)).linear, file = NewLayerFile(scene), weights = new byte[n] });
                    Add("Grass", 96, 128, 66);
                    Add("Dirt", 118, 96, 70);
                    Add("Rock", 112, 108, 102);
                    Add("Sand", 190, 174, 128);
                    AutoPaint(scene);
                    status = "Made four paint layers and painted them by slope. You can undo this.";
                }, TfButtonStyle.Primary, TfIcon.Brush);
                make.style.alignSelf = Align.FlexStart;
                card.Add(make);
                page.Add(card);
                return page;
            }

            // ---- the brush ----
            var brush = TfUi.Card();
            brush.Add(BrushButton(page, BrushKind.GroundPaint, "Paint the ground", "Turns the brush on or off. While it is on, clicks in the Scene view paint instead of selecting. Shift does the opposite."));
            brush.Add(TfUi.Space(8));
            var tiles = new VisualElement { style = { flexDirection = FlexDirection.Row, flexWrap = Wrap.Wrap } };
            var tileButtons = new List<Button>();
            var kindHelp = TfUi.Text("", TfUi.BodySize, p.text);
            kindHelp.style.unityFontStyleAndWeight = FontStyle.Italic;
            var patternSize = TfUi.Slider("Patch size (m)", "How big each patch is, in metres.", 1f, 60f, s.patternSize, v => { s.patternSize = v; SaveBrush(); });
            var density = TfUi.Slider("Spots (%)", "How much of the circle gets a spot.", 1f, 100f, s.density * 100f, v => { s.density = v / 100f; SaveBrush(); });
            var layerChoice = TfUi.Choice("Layer", "Which ground layer the brush paints.", scene.layers.Select(l => l.name).ToList(), s.layerIndex, i => { s.layerIndex = i; SaveBrush(); });
            void ShowKind()
            {
                for (int i = 0; i < tileButtons.Count; i++)
                {
                    bool sel = i == (int)s.paintKind;
                    TfUi.Border(tileButtons[i], sel ? p.accent : p.border, sel ? 2f : 1f);
                }
                kindHelp.text = PaintKindHelp[(int)s.paintKind];
                Visible(patternSize, s.paintKind == PaintKind.Patches);
                Visible(density, s.paintKind == PaintKind.Speckles);
                layerChoice.SetEnabled(s.paintKind != PaintKind.Blend);
            }
            foreach (PaintKind kind in Enum.GetValues(typeof(PaintKind)))
            {
                var k = kind;
                var b = TfUi.Button(k.ToString(), PaintKindHelp[(int)k], () =>
                {
                    s.paintKind = k;
                    SaveBrush();
                    ShowKind();
                    status = $"Ground paint brush: {k}.";
                });
                b.style.width = new Length(18, LengthUnit.Percent);
                b.style.flexGrow = 1;
                b.style.minHeight = 30f;
                TfUi.Margin(b, 0, 6, 6, 0);
                tileButtons.Add(b);
                tiles.Add(b);
            }
            brush.Add(tiles);
            brush.Add(kindHelp);
            brush.Add(TfUi.Space(6));
            brush.Add(layerChoice);
            brush.Add(TfUi.Slider("Brush size (m)", "Distance from the centre of the circle to its edge, in metres.", 0.5f, 100f, s.radius, v => { s.radius = v; SaveBrush(); }));
            brush.Add(TfUi.Slider("Strength", "How fast the layer builds up: 0.1 = gently, 1 = at once.", 0.05f, 1f, s.strength, v => { s.strength = v; SaveBrush(); }));
            brush.Add(patternSize);
            brush.Add(density);
            brush.Add(TfUi.Hint("Click or drag in the Scene view. Hold Shift to do the opposite."));
            ShowKind();
            page.Add(brush);
            page.Add(TfUi.Space(6));

            // ---- limits ----
            var limits = new TfSection("groundpaint", "limits", TfKind.Shape, "Only paint where",
                () => (s.slopeLimit ? $"slope {s.slopeMin:0}° to {s.slopeMax:0}°" : "any slope") + ", " + (s.heightLimit ? $"height {s.heightMin:0.#} to {s.heightMax:0.#} m" : "any height"));
            limits.Body.Add(TfUi.Hint("Limits keep the brush to the right ground, so rock goes only on cliffs or snow only up high. Each edge fades over a short band so there is no hard line."));
            var slopeMin = TfUi.Slider("Slope from (°)", "Flattest ground the brush paints. 0° is flat.", 0f, 90f, s.slopeMin, v => { s.slopeMin = v; SaveBrush(); limits.Refresh(); });
            var slopeMax = TfUi.Slider("Slope to (°)", "Steepest ground the brush paints. 90° is a wall.", 0f, 90f, s.slopeMax, v => { s.slopeMax = v; SaveBrush(); limits.Refresh(); });
            var heightMin = TfUi.Slider("Height from (m)", "Lowest ground the brush paints, in metres.", -500f, 2000f, s.heightMin, v => { s.heightMin = v; SaveBrush(); limits.Refresh(); });
            var heightMax = TfUi.Slider("Height to (m)", "Highest ground the brush paints, in metres.", -500f, 2000f, s.heightMax, v => { s.heightMax = v; SaveBrush(); limits.Refresh(); });
            void ShowLimits()
            {
                Visible(slopeMin, s.slopeLimit); Visible(slopeMax, s.slopeLimit);
                Visible(heightMin, s.heightLimit); Visible(heightMax, s.heightLimit);
            }
            limits.Body.Add(TfUi.Toggle("Limit by slope", "Paint only where the ground is between two slopes.", s.slopeLimit, v => { s.slopeLimit = v; SaveBrush(); ShowLimits(); limits.Refresh(); }));
            limits.Body.Add(slopeMin);
            limits.Body.Add(slopeMax);
            limits.Body.Add(TfUi.Toggle("Limit by height", "Paint only where the ground is between two heights.", s.heightLimit, v => { s.heightLimit = v; SaveBrush(); ShowLimits(); limits.Refresh(); }));
            limits.Body.Add(heightMin);
            limits.Body.Add(heightMax);
            ShowLimits();
            page.Add(limits);

            // ---- layers ----
            var layers = new TfSection("groundpaint", "layers", TfKind.Look, "Layers",
                () => $"{scene.layers.Count} of {MaxLayers}: " + string.Join(", ", scene.layers.Select(l => l.name)), true);
            layers.Body.Add(TfUi.Hint("Top to bottom is TerraForge's order. Every change can be undone, and Save back sends the layers to TerraForge."));
            for (int i = 0; i < scene.layers.Count; i++)
                layers.Body.Add(LayerRow(scene, i));
            var addRow = TfUi.Row();
            addRow.style.marginTop = 6f;
            var add = TfUi.Button("Add a layer", $"Adds an empty layer at the bottom. A ground can have up to {MaxLayers} layers.", () =>
            {
                Undo.RegisterCompleteObjectUndo(scene, "Add a ground layer");
                scene.layers.Add(new GroundLayer { name = UniqueLayerName(scene, "New layer"), color = new Color(0.5f, 0.5f, 0.5f), file = NewLayerFile(scene), weights = new byte[scene.pointsX * scene.pointsZ] });
                EditorUtility.SetDirty(scene);
                status = "Added a layer. Paint it with the brush. You can undo this.";
            }, TfButtonStyle.Normal, TfIcon.Parts);
            add.SetEnabled(scene.layers.Count < MaxLayers);
            addRow.Add(add);
            layers.Body.Add(addRow);
            page.Add(layers);

            // ---- whole ground ----
            var whole = new TfSection("groundpaint", "whole", TfKind.World, "Whole ground", () => "Auto paint by slope, or fill with one layer");
            whole.Body.Add(TfUi.Hint("These repaint all of the ground at once. You can undo each one."));
            var auto = TfUi.Button("Auto paint by slope", "Paints the first four layers by the ground's shape: the first on flat ground, the second on gentle slopes, the third on steep slopes and the fourth in the lowest places. Layers after the fourth are cleared. You can undo this.", () =>
            {
                Undo.RegisterCompleteObjectUndo(scene, "Auto paint by slope");
                AutoPaint(scene);
                status = "Painted the ground by slope. You can undo this.";
            }, TfButtonStyle.Normal, TfIcon.Sparkle);
            auto.style.alignSelf = Align.FlexStart;
            whole.Body.Add(auto);
            int fillWith = Mathf.Clamp(s.layerIndex, 0, scene.layers.Count - 1);
            var fillRow = TfUi.Row();
            fillRow.style.marginTop = 6f;
            var fillButton = TfUi.Button("Fill", "Covers all of the ground with the chosen layer and clears the others. You can undo this.", () =>
            {
                var layer = scene.layers[fillWith];
                Undo.RegisterCompleteObjectUndo(scene, "Fill with " + layer.name);
                for (int l = 0; l < scene.layers.Count; l++)
                {
                    var w = scene.layers[l].weights;
                    for (int i = 0; i < w.Length; i++) w[i] = l == fillWith ? (byte)255 : (byte)0;
                }
                EditorUtility.SetDirty(scene);
                scene.RefreshGroundColor();
                status = $"Filled the ground with {layer.name}. You can undo this.";
            });
            var fillChoice = TfUi.Choice("Fill with", "The layer that covers all of the ground.", scene.layers.Select(l => l.name).ToList(), fillWith, i => fillWith = i);
            fillChoice.style.flexGrow = 1;
            TfUi.Add(fillRow, fillChoice, fillButton);
            whole.Body.Add(fillRow);
            page.Add(whole);
            return page;
        }

        VisualElement LayerRow(TerraForgeScene scene, int index)
        {
            var p = TfUi.Pal;
            var layer = scene.layers[index];
            var box = new VisualElement();
            box.style.borderBottomWidth = 1f;
            box.style.borderBottomColor = p.border;
            TfUi.Pad(box, 6, 0);

            var row = TfUi.Row(6);
            row.style.alignItems = Align.Center;
            var colour = new ColorField { value = layer.color.gamma, showAlpha = false, hdr = false, tooltip = "The colour this layer gives the ground." };
            colour.style.width = 44f;
            colour.RegisterValueChangedCallback(e =>
            {
                Undo.RecordObject(scene, "Change layer colour");
                layer.color = e.newValue.linear;
                EditorUtility.SetDirty(scene);
                scene.RefreshGroundColor();
                status = $"Changed the {layer.name} colour. You can undo this.";
            });
            var name = new TextField { value = layer.name, isDelayed = true, tooltip = "The layer's name. Press Enter to keep a new name." };
            name.style.flexGrow = 1;
            name.RegisterValueChangedCallback(e =>
            {
                string n = e.newValue.Trim();
                if (n.Length == 0 || n == layer.name) { name.SetValueWithoutNotify(layer.name); return; }
                Undo.RecordObject(scene, "Rename layer");
                status = $"Renamed {layer.name} to {n}. You can undo this.";
                layer.name = n;
                EditorUtility.SetDirty(scene);
            });
            var share = TfUi.Hint($"{Coverage(layer) * 100f:0}%");
            share.tooltip = "How much of the ground this layer covers.";
            share.style.width = 38f;
            share.style.unityTextAlign = TextAnchor.MiddleRight;
            row.Add(colour);
            row.Add(name);
            row.Add(share);

            Button Small(string label, string tip, Action click)
            {
                var b = TfUi.Button(label, tip, click, TfButtonStyle.Quiet);
                b.style.minWidth = 0f;
                TfUi.Pad(b, 2, 6);
                return b;
            }
            var up = Small("Up", "Moves this layer up one place.", () => MoveLayer(scene, index, index - 1));
            up.SetEnabled(index > 0);
            var down = Small("Down", "Moves this layer down one place.", () => MoveLayer(scene, index, index + 1));
            down.SetEnabled(index < scene.layers.Count - 1);
            var copy = Small("Copy", "Adds a copy below this one. Where this layer is painted, the two share it half and half, so the ground looks the same.", () =>
            {
                Undo.RegisterCompleteObjectUndo(scene, "Copy layer");
                var w = layer.weights;
                var half = new byte[w.Length];
                for (int i = 0; i < w.Length; i++) { half[i] = (byte)(w[i] / 2); w[i] = (byte)(w[i] - half[i]); }
                scene.layers.Insert(index + 1, new GroundLayer { name = UniqueLayerName(scene, layer.name + " 2"), color = layer.color, file = NewLayerFile(scene), weights = half });
                EditorUtility.SetDirty(scene);
                status = $"Copied {layer.name}. You can undo this.";
            });
            copy.SetEnabled(scene.layers.Count < MaxLayers);
            var removeBox = new VisualElement();
            var remove = Small("Remove…", "Removes this layer. You choose which layer takes over where it was painted.", () =>
            {
                if (removeBox.childCount > 0) { removeBox.Clear(); return; }
                var others = Enumerable.Range(0, scene.layers.Count).Where(i => i != index).ToList();
                int into = others[0];
                var r = TfUi.Row();
                r.style.marginTop = 4f;
                var pick = TfUi.Choice("Remove it; its ground goes to", "The layer that covers the ground where this one was painted.", others.Select(i => scene.layers[i].name).ToList(), 0, i => into = others[i]);
                pick.style.flexGrow = 1;
                var go = TfUi.Button("Remove", $"Removes {layer.name}. You can undo this.", () =>
                {
                    Undo.RegisterCompleteObjectUndo(scene, "Remove layer " + layer.name);
                    var target = scene.layers[into].weights;
                    for (int i = 0; i < target.Length && i < layer.weights.Length; i++)
                        target[i] = (byte)Mathf.Min(255, target[i] + layer.weights[i]);
                    status = $"Removed {layer.name}; {scene.layers[into].name} took its ground. You can undo this.";
                    scene.layers.RemoveAt(index);
                    var bs = Brushes.Settings;
                    bs.layerIndex = Mathf.Clamp(bs.layerIndex > index ? bs.layerIndex - 1 : bs.layerIndex, 0, scene.layers.Count - 1);
                    bs.Save();
                    EditorUtility.SetDirty(scene);
                    scene.RefreshGroundColor();
                });
                TfUi.Add(r, pick, go);
                removeBox.Add(r);
            });
            remove.SetEnabled(scene.layers.Count > 1);
            var buttons = TfUi.Row(4);
            buttons.style.marginTop = 4f;
            TfUi.Add(buttons, up, down, copy, remove);
            box.Add(row);
            box.Add(buttons);
            box.Add(removeBox);
            return box;
        }

        static void MoveLayer(TerraForgeScene scene, int from, int to)
        {
            if (to < 0 || to >= scene.layers.Count) return;
            Undo.RegisterCompleteObjectUndo(scene, "Move layer");
            var layer = scene.layers[from];
            scene.layers.RemoveAt(from);
            scene.layers.Insert(to, layer);
            var s = Brushes.Settings;
            if (s.layerIndex == from) s.layerIndex = to;
            else if (s.layerIndex == to) s.layerIndex = from;
            s.Save();
            EditorUtility.SetDirty(scene);
            scene.RefreshGroundColor();
        }

        static float Coverage(GroundLayer layer)
        {
            if (layer.weights == null || layer.weights.Length == 0) return 0f;
            long sum = 0;
            foreach (byte b in layer.weights) sum += b;
            return sum / (255f * layer.weights.Length);
        }

        static string UniqueLayerName(TerraForgeScene scene, string name)
        {
            if (scene.layers.All(l => l.name != name)) return name;
            for (int k = 2; ; k++)
            {
                string n = $"{name} {k}";
                if (scene.layers.All(l => l.name != n)) return n;
            }
        }

        /// <summary>A weights file name no other layer uses, so Save back never writes two layers to one file.</summary>
        static string NewLayerFile(TerraForgeScene scene)
        {
            for (int k = 0; ; k++)
            {
                string f = $"terrain/unity_layer_{k}.u8";
                if (scene.layers.All(l => l.file != f)) return f;
            }
        }

        /// <summary>TerraForge's auto_paint: grass on flat ground, dirt on gentle slopes, rock on steep slopes, sand lowest.</summary>
        static void AutoPaint(TerraForgeScene scene)
        {
            int w = scene.pointsX, d = scene.pointsZ, n = Mathf.Min(scene.layers.Count, 4);
            float s = scene.spacing;
            var heights = new float[w * d];
            float lo = float.MaxValue, hi = float.MinValue;
            Brushes.Scene = scene;
            try
            {
                for (int k = 0; k < d; k++)
                {
                    if ((k & 31) == 0) EditorUtility.DisplayProgressBar("Auto paint by slope", "Reading the ground", 0.5f * k / d);
                    for (int i = 0; i < w; i++)
                    {
                        float h = scene.GroundHeight(i * s, k * s);
                        heights[k * w + i] = h;
                        lo = Mathf.Min(lo, h); hi = Mathf.Max(hi, h);
                    }
                }
                float span = Mathf.Max(hi - lo, 1e-3f);
                var mix = new float[scene.layers.Count];
                for (int k = 0; k < d; k++)
                {
                    if ((k & 31) == 0) EditorUtility.DisplayProgressBar("Auto paint by slope", "Painting", 0.5f + 0.5f * k / d);
                    for (int i = 0; i < w; i++)
                    {
                        int at = k * w + i;
                        float slope = Brushes.SlopeAt(i * s, k * s);
                        float low = 1f - Mathf.SmoothStep(0f, 1f, Mathf.InverseLerp(0.04f, 0.1f, (heights[at] - lo) / span));
                        float rock = Mathf.SmoothStep(0f, 1f, Mathf.InverseLerp(34f, 44f, slope));
                        float dirt = Mathf.SmoothStep(0f, 1f, Mathf.InverseLerp(22f, 32f, slope)) * (1f - rock);
                        float sand = low * (1f - rock) * (1f - dirt);
                        float grass = Mathf.Max(1f - rock - dirt - sand, 0f);
                        float[] want = { grass, dirt, rock, sand };
                        for (int x = n; x < 4; x++) { want[0] += want[x]; want[x] = 0f; }
                        for (int l = 0; l < mix.Length; l++) mix[l] = l < 4 ? want[l] : 0f;
                        Brushes.Store(at, mix);
                    }
                }
            }
            finally
            {
                EditorUtility.ClearProgressBar();
            }
            EditorUtility.SetDirty(scene);
            scene.RefreshGroundColor();
        }
    }
}
