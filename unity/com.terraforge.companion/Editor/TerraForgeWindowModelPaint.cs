using System;
using System.Collections.Generic;
using System.Linq;
using System.Text;
using UnityEditor;
using UnityEditor.UIElements;
using UnityEngine;
using UnityEngine.UIElements;

namespace TerraForge.EditorTools
{
    /// <summary>
    /// The Paint on models page: TerraForge's Paint texture tool in Unity. Brushes and presets,
    /// layers with masks and smart materials, Project a picture, and saving texture sets for
    /// Unity's Lit material. The painting itself is in <see cref="ModelPainting"/>.
    /// </summary>
    public partial class TerraForgeWindow
    {
        int modelPaintSize = 1024;

        string ModelPaintSignature()
        {
            var pt = ModelPainting.Current;
            if (pt == null)
            {
                var go = Selection.activeGameObject;
                return string.Join("|", "none", go != null ? go.GetHashCode() : 0, ModelPainting.CanPaint(go),
                    go != null && ModelPainting.HasUvs(go), ModelPainting.HasSaved(go), ModelPainting.Version);
            }
            var sb = new StringBuilder();
            sb.Append(pt.GetHashCode()).Append('|').Append(ModelPainting.Version).Append('|').Append(pt.active).Append(pt.onMask)
                .Append(PaintBrush.On).Append((int)PaintBrush.Tool).Append(pt.unsaved);
            foreach (var L in pt.layers)
                sb.Append('|').Append(L.GetHashCode()).Append(L.s.name).Append(L.s.shown).Append(L.s.fill).Append(L.s.hasMask);
            return sb.ToString();
        }

        VisualElement ModelPaintPage()
        {
            var page = new VisualElement();
            var pt = ModelPainting.Current;
            if (pt == null || pt.target == null)
            {
                page.Add(ModelPaintStartCard());
                return page;
            }
            page.Add(ModelPaintTopCard(pt));
            page.Add(TfUi.Space(6));
            page.Add(ModelPaintBrushSection(pt));
            page.Add(ModelPaintLayersSection(pt));
            page.Add(ModelPaintSaveSection(pt));
            page.Add(ModelPaintSettingsSection(pt));
            return page;
        }

        // ---------- starting ----------

        VisualElement ModelPaintStartCard()
        {
            var p = TfUi.Pal;
            var card = TfUi.Card();
            card.Add(TfUi.Text("Paint on a model", TfUi.HeadingSize, p.text, bold: true));
            card.Add(TfUi.Hint("Paint colour, roughness, metal, bumps and glow straight onto a model in the Scene view, in layers, then save a texture set for Unity's Lit material."));
            card.Add(TfUi.Space(8));
            var go = Selection.activeGameObject;
            string why = ModelPainting.CanPaint(go);
            if (why != null)
            {
                card.Add(TfUi.Notice(why));
                return card;
            }
            var shape = go.GetComponent<TerraForgeShape>();
            if (shape != null)
            {
                card.Add(TfUi.Notice(go.name + " is a TerraForge shape, which makes its mesh again from its settings. Save it as a mesh asset first, so the painting stays in place.", TfNotice.Warning,
                    TfUi.Button("Save as a mesh asset", "Keeps this shape as a plain mesh in Assets/TerraForge/Models. Its settings are no longer kept. You can undo this.",
                        () => { status = BakeShape(shape); RebuildPage(); }, TfButtonStyle.Primary, TfIcon.Files)));
                return card;
            }
            if (Type.GetType("UnityEngine.ProBuilder.ProBuilderMesh, Unity.ProBuilder") is Type pb && go.GetComponent(pb) != null)
                card.Add(TfUi.Notice("ProBuilder can lay out this model's faces again when you edit its shape, and the painting would then not fit. Finish the shape first.", TfNotice.Info));

            if (!ModelPainting.HasUvs(go))
            {
                card.Add(TfUi.Notice("Painting needs a UV layout, so every face has its own place on the picture. " + go.name + " has none yet.", TfNotice.Warning,
                    TfUi.Button("Lay out the faces", "Unity's unwrapper lays the faces flat on a copy of the mesh, cut along seams. You can undo this.",
                        () => { status = ModelPainting.MakeUvs(go); RebuildPage(); }, TfButtonStyle.Primary, TfIcon.Shape)));
                return card;
            }

            var sizes = ModelPainting.Sizes.ToList();
            card.Add(TfUi.Choice("Picture size", "Texels across each map. 2048 suits a prop seen up close; 1024 is fine for small things. Bigger takes more memory and paints more slowly.",
                sizes.Select(s => s + " × " + s).ToList(), Mathf.Max(0, sizes.IndexOf(modelPaintSize)), i => modelPaintSize = sizes[i]));
            card.Add(TfUi.Space(6));
            var row = TfUi.Row();
            TfUi.Add(row, TfUi.Button("Start painting " + go.name, "Adds a grey base and an empty paint layer, and puts a painted material on the model. Then drag on it in the Scene view.",
                () => { status = ModelPainting.Start(go, modelPaintSize); RebuildPage(); }, TfButtonStyle.Primary, TfIcon.Brush));
            if (ModelPainting.HasSaved(go))
                TfUi.Add(row, TfUi.Button("Open saved painting", "Reads this model's layers from its painting folder, to carry on where you left off.",
                    () => { status = ModelPainting.Open(go); RebuildPage(); }, TfButtonStyle.Normal, TfIcon.Files));
            card.Add(row);
            card.Add(TfUi.Space(6));
            card.Add(TfUi.Hint("The textures and the painted material go in " + ModelPainting.FolderFor(go) + "."));
            return card;
        }

        // ---------- while painting ----------

        VisualElement ModelPaintTopCard(ModelPainting pt)
        {
            var p = TfUi.Pal;
            var card = TfUi.Card();
            card.Add(TfUi.Text("Painting " + pt.target.name, TfUi.HeadingSize, p.text, bold: true));
            card.Add(TfUi.Hint(PaintBrush.On
                ? (PaintBrush.Tool == ModelBrushTool.Project
                    ? "Place the picture in the Brush section, then press Project."
                    : "Drag on the model in the Scene view to paint. Shift takes paint away. [ and ] change the size. Esc puts the brush down.")
                : "The brush is down, so the Scene view works as usual."));
            card.Add(TfUi.Space(6));
            var row = TfUi.Row();
            if (!PaintBrush.On)
                TfUi.Add(row, TfUi.Button("Paint in the Scene view", "Picks the brush up again. Esc puts it down.", () =>
                {
                    PaintBrush.On = true;
                    Brushes.Settings.active = BrushKind.None;
                    if (SceneView.lastActiveSceneView != null) SceneView.lastActiveSceneView.Focus();
                    RebuildPage();
                }, TfButtonStyle.Primary, TfIcon.Brush));
            TfUi.Add(row,
                TfUi.Button("Show the model", "Selects the model and frames it in the Scene view.", () =>
                {
                    Selection.activeGameObject = pt.target;
                    if (SceneView.lastActiveSceneView != null) SceneView.lastActiveSceneView.FrameSelected();
                }, TfButtonStyle.Quiet, TfIcon.Focus),
                TfUi.Button(pt.unsaved ? "Save" : "Saved", "Saves the texture set and the layers.", () =>
                {
                    status = pt.SaveTextures() + " " + pt.SaveLayers();
                    RebuildPage();
                }, pt.unsaved ? TfButtonStyle.Primary : TfButtonStyle.Normal, TfIcon.Tick),
                TfUi.Button("Stop painting", "Puts the brush away. The model keeps the textures you saved last.", () => StopModelPainting(pt), TfButtonStyle.Quiet, TfIcon.Cross));
            card.Add(row);

            if (pt.overlap > 0.02f)
            {
                card.Add(TfUi.Space(6));
                card.Add(TfUi.Notice($"About {Mathf.RoundToInt(pt.overlap * 100f)}% of the picture is shared by faces in different places, so paint on one face also shows on another. Lay the faces out again to give each its own place.",
                    TfNotice.Warning, TfUi.Button("Lay out again", "Stops painting, lays the faces out on a copy of the mesh, then you can start again. You can undo this.", () =>
                    {
                        if (pt.unsaved && !EditorUtility.DisplayDialog("Lay out the faces again", "The painting so far won't fit the new layout. Lay out the faces anyway?", "Lay out", "Cancel")) return;
                        var go = pt.target;
                        pt.Stop();
                        status = ModelPainting.MakeUvs(go);
                        RebuildPage();
                    })));
            }
            if (pt.SeveralMaterials)
            {
                card.Add(TfUi.Space(6));
                card.Add(TfUi.Notice("All of " + pt.target.name + "'s material slots use the painted material now. Ctrl+Z puts the old materials back.", TfNotice.Info));
            }
            return card;
        }

        void StopModelPainting(ModelPainting pt)
        {
            if (pt.unsaved)
            {
                int choice = EditorUtility.DisplayDialogComplex("Stop painting " + pt.target.name, "Save the painting first? Without saving, the model keeps the textures you saved last.",
                    "Save and stop", "Cancel", "Stop without saving");
                if (choice == 1) return;
                if (choice == 0) status = pt.SaveTextures() + " " + pt.SaveLayers();
            }
            pt.Stop();
            if (string.IsNullOrEmpty(status) || !status.StartsWith("Saved")) status = "Stopped painting.";
            RebuildPage();
        }

        // ---------- brush ----------

        static ColorField PaintColour(string label, string tip, Color value, Action<Color> changed)
        {
            var f = new ColorField(label) { value = value, showAlpha = false, hdr = false, tooltip = tip };
            f.RegisterValueChangedCallback(e => changed(e.newValue));
            return f;
        }

        VisualElement ModelPaintBrushSection(ModelPainting pt)
        {
            var p = TfUi.Pal;
            var section = new TfSection("modelpaint", "brush", TfKind.Look, "Brush",
                () => PaintPresets.Label(PaintBrush.Tool) + (PaintBrush.Tool == ModelBrushTool.Project ? "" : ", " + PaintBrush.Radius.ToString("0.###") + " m"), true);
            var body = section.Body;

            var tools = TfUi.Row(6);
            foreach (ModelBrushTool t in Enum.GetValues(typeof(ModelBrushTool)))
            {
                var tool = t;
                tools.Add(TfUi.Button(PaintPresets.Label(tool), PaintPresets.Help(tool), () =>
                {
                    PaintBrush.Tool = tool;
                    PaintBrush.Save();
                    SceneView.RepaintAll();
                    RebuildPage();
                }, tool == PaintBrush.Tool ? TfButtonStyle.Primary : TfButtonStyle.Normal,
                    tool == ModelBrushTool.Erase ? TfIcon.Cross : tool == ModelBrushTool.Project ? TfIcon.Picture : TfIcon.Brush));
            }
            body.Add(tools);
            body.Add(TfUi.Space(8));

            if (PaintBrush.Tool == ModelBrushTool.Project)
            {
                body.Add(TfUi.Object<Texture2D>("Picture", "The picture to lay onto the model, such as a logo, a decal or a photo.", PaintBrush.Picture, t => { PaintBrush.Picture = t; SceneView.RepaintAll(); }));
                body.Add(TfUi.Slider("Across", "Where the picture sits across the Scene view, from left to right.", 0f, 1f, PaintBrush.PictureX, v => { PaintBrush.PictureX = v; SceneView.RepaintAll(); }));
                body.Add(TfUi.Slider("Up and down", "Where the picture sits in the Scene view, from the bottom to the top.", 0f, 1f, PaintBrush.PictureY, v => { PaintBrush.PictureY = v; SceneView.RepaintAll(); }));
                body.Add(TfUi.Slider("Size", "How tall the picture is, as a part of the Scene view's height.", 0.05f, 1.5f, PaintBrush.PictureSize, v => { PaintBrush.PictureSize = v; SceneView.RepaintAll(); }));
                body.Add(TfUi.Slider("Turn", "Turns the picture, in degrees.", -180f, 180f, PaintBrush.PictureTurn, v => { PaintBrush.PictureTurn = v; SceneView.RepaintAll(); }));
                body.Add(TfUi.Slider("Strength", "How strongly the picture covers what is under it.", 0f, 1f, PaintBrush.PictureStrength, v => PaintBrush.PictureStrength = v));
                body.Add(TfUi.Hint("Base colour comes from the picture; the other ticked channels below use the brush values. The picture shows faded over the Scene view where it will land."));
                var go = TfUi.Row();
                go.Add(TfUi.Button("Project", "Lays the picture onto the parts of the model that face the Scene view. Ctrl+Z takes it back.", () =>
                {
                    var view = SceneView.lastActiveSceneView;
                    status = pt.Project(view != null ? view.camera : null);
                }, TfButtonStyle.Primary, TfIcon.Picture));
                body.Add(go);
                body.Add(TfUi.Space(8));
            }
            else
            {
                body.Add(TfUi.Text("Ready-made brushes", TfUi.BodySize, p.text, bold: true));
                var presets = PaintPresets.Brushes();
                var tiles = new VisualElement { style = { flexDirection = FlexDirection.Row, flexWrap = Wrap.Wrap } };
                for (int i = 0; i < presets.Count; i++)
                {
                    int k = i;
                    var b = TfUi.Button(presets[k].name, presets[k].help + " Keeps the size you have.", () => { PaintBrush.Use(presets[k], k); RebuildPage(); },
                        k == PaintBrush.Preset ? TfButtonStyle.Primary : TfButtonStyle.Normal);
                    b.style.width = new Length(31, LengthUnit.Percent);
                    b.style.flexGrow = 1;
                    TfUi.Margin(b, 0, 6, 6, 0);
                    tiles.Add(b);
                }
                body.Add(tiles);
                body.Add(TfUi.Slider("Size (metres)", "Brush radius in metres on the model. Keys: [ and ] in the Scene view.", 0.002f, 2f, PaintBrush.Radius, v => { PaintBrush.Radius = v; PaintBrush.Save(); }));
                body.Add(TfUi.Slider("Hardness", "0 is a soft edge that fades out; 1 is a crisp edge.", 0f, 1f, PaintBrush.Hardness, v => { PaintBrush.Hardness = v; PaintBrush.Save(); }));
                body.Add(TfUi.Slider("Flow", "How much paint each dab puts down. Low flow builds up slowly as you go over a place again.", 0.01f, 1f, PaintBrush.Flow, v => { PaintBrush.Flow = v; PaintBrush.Save(); }));
                body.Add(TfUi.Slider("Spacing", "How far apart the dabs are along a stroke, as a part of the size. Small spacing makes smooth lines.", 0.03f, 1f, PaintBrush.Spacing, v => { PaintBrush.Spacing = v; PaintBrush.Save(); }));
                body.Add(TfUi.Space(6));
            }

            body.Add(TfUi.Text("Paints into", TfUi.BodySize, p.text, bold: true));
            var ticks = new VisualElement { style = { flexDirection = FlexDirection.Row, flexWrap = Wrap.Wrap } };
            foreach (var c in PaintPresets.Channels)
            {
                var ch = c;
                var t = TfUi.Toggle(PaintPresets.Label(ch), PaintPresets.Help(ch), (PaintBrush.Channels & ch) != 0, on =>
                {
                    PaintBrush.Channels = on ? PaintBrush.Channels | ch : PaintBrush.Channels & ~ch;
                    PaintBrush.Save();
                });
                t.style.minWidth = 120f;
                t.style.marginRight = 8f;
                ticks.Add(t);
            }
            body.Add(ticks);
            body.Add(TfUi.Space(4));
            var v0 = PaintBrush.Values;
            body.Add(PaintColour("Base colour", PaintPresets.Help(PaintChannels.BaseColour), v0.baseColour, c => { var v = PaintBrush.Values; v.baseColour = c; PaintBrush.Values = v; PaintBrush.Preset = -1; }));
            body.Add(TfUi.Slider("Roughness", PaintPresets.Help(PaintChannels.Roughness), 0f, 1f, v0.roughness, x => { var v = PaintBrush.Values; v.roughness = x; PaintBrush.Values = v; }));
            body.Add(TfUi.Slider("Metal", PaintPresets.Help(PaintChannels.Metal), 0f, 1f, v0.metal, x => { var v = PaintBrush.Values; v.metal = x; PaintBrush.Values = v; }));
            body.Add(TfUi.Slider("Height", PaintPresets.Help(PaintChannels.Height) + " Higher raises bumps, lower carves grooves.", 0f, 1f, v0.height, x => { var v = PaintBrush.Values; v.height = x; PaintBrush.Values = v; }));
            body.Add(PaintColour("Glow", PaintPresets.Help(PaintChannels.Glow), v0.glow, c => { var v = PaintBrush.Values; v.glow = c; PaintBrush.Values = v; }));
            body.Add(TfUi.Space(4));
            if (PaintBrush.Tool != ModelBrushTool.Project)
            {
                body.Add(TfUi.Toggle("Only paint what faces me", "Leaves the sides of the model that face away from the Scene view alone, so paint doesn't go through to the back.", PaintBrush.FrontOnly, on => { PaintBrush.FrontOnly = on; PaintBrush.Save(); }));
                body.Add(TfUi.Toggle("Mirror left and right", "Paints the same stroke on the other side of the model too, across its own X axis.", PaintBrush.Mirror, on => { PaintBrush.Mirror = on; PaintBrush.Save(); SceneView.RepaintAll(); }));
            }
            return section;
        }

        // ---------- layers ----------

        VisualElement ModelPaintLayersSection(ModelPainting pt)
        {
            var p = TfUi.Pal;
            var section = new TfSection("modelpaint", "layers", TfKind.Parts, "Layers",
                () => pt.layers.Count + " layers, painting on " + (pt.Active != null ? pt.Active.s.name : "none") + (pt.onMask ? " (its mask)" : ""), true);
            var body = section.Body;
            body.Add(TfUi.Hint("The top layer covers the ones under it. Pick a layer to paint on it or change it."));
            body.Add(TfUi.Space(4));

            var list = new VisualElement();
            TfUi.Border(list, p.border);
            TfUi.Round(list, 4);
            for (int k = pt.layers.Count - 1; k >= 0; k--)
            {
                int index = k;
                var L = pt.layers[k];
                bool on = k == pt.active;
                var row = new VisualElement { style = { flexDirection = FlexDirection.Row, alignItems = Align.Center } };
                TfUi.Pad(row, 4, 6);
                row.style.backgroundColor = on ? p.accentSoft : Color.clear;
                row.style.borderLeftWidth = 3f;
                row.style.borderLeftColor = on ? p.accent : Color.clear;
                if (k > 0)
                {
                    row.style.borderBottomWidth = 1f;
                    row.style.borderBottomColor = p.border;
                }
                row.tooltip = "Click to paint on " + L.s.name + " or change it.";
                var eye = TfUi.Button(L.s.shown ? "Hide" : "Show", L.s.shown ? "Hides this layer." : "Shows this layer.", () =>
                {
                    pt.RecordLayers((L.s.shown ? "Hide " : "Show ") + L.s.name);
                    L.s.shown = !L.s.shown;
                    pt.AfterLayersChange(false, true);
                }, TfButtonStyle.Quiet, L.s.shown ? TfIcon.Circle : TfIcon.Cross);
                eye.style.width = 74f;
                row.Add(eye);
                var name = TfUi.Text(L.s.name, TfUi.BodySize, L.s.shown ? p.text : p.text2, bold: on);
                name.style.flexGrow = 1;
                name.style.marginLeft = 6f;
                row.Add(name);
                row.Add(TfUi.Hint((L.s.fill ? "Fill" : "Paint") + (L.s.hasMask ? ", mask" : "") + (L.s.opacity < 0.999f ? ", " + Mathf.RoundToInt(L.s.opacity * 100f) + "%" : "")));
                row.RegisterCallback<ClickEvent>(_ =>
                {
                    if (pt.active == index) return;
                    pt.active = index;
                    if (!pt.layers[index].s.hasMask) pt.onMask = false;
                    RebuildPage();
                });
                list.Add(row);
            }
            body.Add(list);
            body.Add(TfUi.Space(6));

            var buttons = new VisualElement { style = { flexDirection = FlexDirection.Row, flexWrap = Wrap.Wrap } };
            void Add(VisualElement b)
            {
                TfUi.Margin(b, 0, 6, 6, 0);
                buttons.Add(b);
            }
            Add(TfUi.Button("Add paint layer", "An empty layer above the chosen one, to paint on.", () =>
            {
                pt.RecordLayers("Add a paint layer");
                var L = pt.NewPaintLayer("Paint " + (pt.layers.Count + 1));
                pt.layers.Insert(pt.active + 1, L);
                pt.active++;
                pt.onMask = false;
                pt.AfterLayersChange(false, true);
            }, TfButtonStyle.Normal, TfIcon.Brush));
            Add(TfUi.Button("Add fill layer", "A layer that covers the whole model with one colour and surface (the brush values). Give it a mask to choose where it shows.", () =>
            {
                pt.RecordLayers("Add a fill layer");
                var v = PaintBrush.Values;
                var s = PaintPresets.Fill("Fill " + (pt.layers.Count + 1), v.baseColour, v.roughness, v.metal);
                s.values = v;
                pt.layers.Insert(pt.active + 1, new PaintLayer { s = s });
                pt.active++;
                pt.onMask = false;
                pt.AfterLayersChange(false, true);
            }, TfButtonStyle.Normal, TfIcon.Amount));
            Add(TfUi.Button("Copy", "Makes a copy of the chosen layer above it.", () =>
            {
                var src = pt.Active;
                if (src == null) return;
                pt.RecordLayers("Copy " + src.s.name);
                var L = new PaintLayer { s = src.s.Clone() };
                L.s.name = src.s.name + " copy";
                if (src.colour != null)
                {
                    L.colour = (Color32[])src.colour.Clone();
                    L.surface = (Color32[])src.surface.Clone();
                    L.cover = (Color32[])src.cover.Clone();
                    L.glow = (Color32[])src.glow.Clone();
                }
                if (src.maskPaint != null) L.maskPaint = (Color32[])src.maskPaint.Clone();
                pt.layers.Insert(pt.active + 1, L);
                pt.active++;
                pt.AfterLayersChange(true, true);
            }, TfButtonStyle.Quiet, TfIcon.Parts));
            Add(TfUi.Button("Up", "Moves the chosen layer up, over the next one.", () =>
            {
                if (pt.active >= pt.layers.Count - 1) return;
                pt.RecordLayers("Move a layer up");
                var L = pt.layers[pt.active];
                pt.layers.RemoveAt(pt.active);
                pt.layers.Insert(pt.active + 1, L);
                pt.active++;
                pt.AfterLayersChange(false, true);
            }, TfButtonStyle.Quiet));
            Add(TfUi.Button("Down", "Moves the chosen layer down, under the one below it.", () =>
            {
                if (pt.active <= 0) return;
                pt.RecordLayers("Move a layer down");
                var L = pt.layers[pt.active];
                pt.layers.RemoveAt(pt.active);
                pt.layers.Insert(pt.active - 1, L);
                pt.active--;
                pt.AfterLayersChange(false, true);
            }, TfButtonStyle.Quiet));
            Add(TfUi.Button("Delete", "Deletes the chosen layer. Ctrl+Z brings it back.", () =>
            {
                if (pt.layers.Count <= 1)
                {
                    status = "A painting needs at least one layer.";
                    return;
                }
                pt.RecordLayers("Delete " + pt.Active.s.name);
                pt.layers.RemoveAt(pt.active);
                pt.active = Mathf.Clamp(pt.active - 1, 0, pt.layers.Count - 1);
                pt.onMask = false;
                pt.AfterLayersChange(false, true);
            }, TfButtonStyle.Quiet, TfIcon.Cross));
            body.Add(buttons);
            body.Add(TfUi.Space(6));

            body.Add(TfUi.Text("Smart materials", TfUi.BodySize, p.text, bold: true));
            body.Add(TfUi.Hint("Ready-made stacks of layers that follow the model's shape: wear on the edges, dirt in the gaps, moss on top. They go above the chosen layer."));
            var smart = new VisualElement { style = { flexDirection = FlexDirection.Row, flexWrap = Wrap.Wrap } };
            foreach (var sm in PaintPresets.SmartMaterials())
            {
                var m = sm;
                var b = TfUi.Button(m.name, m.help, () =>
                {
                    pt.AddSmartMaterial(m);
                    status = "Added " + m.name + ". Change its layers below, or paint on the top one.";
                }, TfButtonStyle.Normal, TfIcon.Sparkle);
                b.style.width = new Length(31, LengthUnit.Percent);
                b.style.flexGrow = 1;
                TfUi.Margin(b, 0, 6, 6, 0);
                smart.Add(b);
            }
            body.Add(smart);
            body.Add(TfUi.Space(6));

            var layer = pt.Active;
            if (layer != null) body.Add(ModelPaintLayerCard(pt, layer));
            return section;
        }

        VisualElement ModelPaintLayerCard(ModelPainting pt, PaintLayer L)
        {
            var p = TfUi.Pal;
            var s = L.s;
            string key = L.GetHashCode().ToString();
            var card = TfUi.Card();
            card.Add(TfUi.Text("Layer: " + s.name, TfUi.HeadingSize - 1f, p.text, bold: true));
            card.Add(TfUi.Hint(s.fill ? "A fill layer covers the whole model. Its mask chooses where it shows." : "A paint layer holds what you paint on it."));
            card.Add(TfUi.Space(4));

            var nameField = new TextField("Name") { value = s.name, isDelayed = true, tooltip = "The layer's name. Press Enter to keep it." };
            nameField.RegisterValueChangedCallback(e =>
            {
                if (string.IsNullOrWhiteSpace(e.newValue) || e.newValue == s.name) return;
                pt.RecordLayers("Rename a layer");
                L.s.name = e.newValue.Trim();
                pt.AfterLayersChange(false, true);
            });
            card.Add(nameField);
            card.Add(TfUi.Slider("Opacity", "How much the layer shows: 1 fully, 0 not at all.", 0f, 1f, s.opacity, v =>
            {
                pt.RecordLayers("Change opacity", "opacity" + key);
                L.s.opacity = v;
                pt.AfterLayersChange(false);
            }));
            var blends = ((PaintBlend[])Enum.GetValues(typeof(PaintBlend))).ToList();
            card.Add(TfUi.Choice("Blend", PaintPresets.Help(s.blend), blends.Select(b => PaintPresets.Label(b)).ToList(), blends.IndexOf(s.blend), i =>
            {
                pt.RecordLayers("Change blend");
                L.s.blend = blends[i];
                pt.AfterLayersChange(false);
            }));

            if (s.fill)
            {
                card.Add(TfUi.Space(6));
                card.Add(TfUi.Text("Changes", TfUi.BodySize, p.text, bold: true));
                var ticks = new VisualElement { style = { flexDirection = FlexDirection.Row, flexWrap = Wrap.Wrap } };
                foreach (var c in PaintPresets.Channels)
                {
                    var ch = c;
                    var t = TfUi.Toggle(PaintPresets.Label(ch), PaintPresets.Help(ch), s.Changes(ch), on =>
                    {
                        pt.RecordLayers("Change what a fill changes");
                        L.s.channels = on ? L.s.channels | (int)ch : L.s.channels & ~(int)ch;
                        pt.AfterLayersChange(false);
                    });
                    t.style.minWidth = 120f;
                    t.style.marginRight = 8f;
                    ticks.Add(t);
                }
                card.Add(ticks);
                card.Add(PaintColour("Base colour", "The fill's colour. With a texture, it tints the texture.", s.values.baseColour, c => { pt.RecordLayers("Change fill colour", "fillcolour" + key); L.s.values.baseColour = c; pt.AfterLayersChange(false); }));
                card.Add(TfUi.Slider("Roughness", PaintPresets.Help(PaintChannels.Roughness), 0f, 1f, s.values.roughness, v => { pt.RecordLayers("Change fill roughness", "fillrough" + key); L.s.values.roughness = v; pt.AfterLayersChange(false); }));
                card.Add(TfUi.Slider("Metal", PaintPresets.Help(PaintChannels.Metal), 0f, 1f, s.values.metal, v => { pt.RecordLayers("Change fill metal", "fillmetal" + key); L.s.values.metal = v; pt.AfterLayersChange(false); }));
                card.Add(TfUi.Slider("Height", PaintPresets.Help(PaintChannels.Height), 0f, 1f, s.values.height, v => { pt.RecordLayers("Change fill height", "fillheight" + key); L.s.values.height = v; pt.AfterLayersChange(false); }));
                card.Add(PaintColour("Glow", PaintPresets.Help(PaintChannels.Glow), s.values.glow, c => { pt.RecordLayers("Change fill glow", "fillglow" + key); L.s.values.glow = c; pt.AfterLayersChange(false); }));

                var presets = ((TexturePreset[])Enum.GetValues(typeof(TexturePreset))).Where(x => x != TexturePreset.Blank).ToList();
                var names = new List<string> { "None" };
                names.AddRange(presets.Select(TextureMaker.Label));
                int at = s.fillPreset >= 0 ? presets.IndexOf((TexturePreset)s.fillPreset) + 1 : 0;
                card.Add(TfUi.Choice("Texture", "A ready-made texture from Terra Forge's texture maker, repeated over the model's UV layout and tinted by the colour.", names, Mathf.Max(0, at), i =>
                {
                    pt.RecordLayers("Change fill texture");
                    L.s.fillPreset = i == 0 ? -1 : (int)presets[i - 1];
                    if (i > 0) L.s.fillPicture = "";
                    pt.AfterLayersChange(false);
                }));
                var pic = string.IsNullOrEmpty(s.fillPicture) ? null : AssetDatabase.LoadAssetAtPath<Texture2D>(s.fillPicture);
                card.Add(TfUi.Object<Texture2D>("Or a picture", "Any picture in the project, repeated over the model's UV layout and tinted by the colour.", pic, t =>
                {
                    pt.RecordLayers("Change fill picture");
                    L.s.fillPicture = t != null ? AssetDatabase.GetAssetPath(t) : "";
                    if (t != null) L.s.fillPreset = -1;
                    pt.AfterLayersChange(false);
                }));
                card.Add(TfUi.Slider("Repeat", "How many times the texture or picture repeats across the UV layout.", 0.1f, 20f, s.repeat, v => { pt.RecordLayers("Change repeat", "repeat" + key); L.s.repeat = v; pt.AfterLayersChange(false); }));
            }

            card.Add(TfUi.Space(8));
            card.Add(TfUi.Text("Mask", TfUi.BodySize, p.text, bold: true));
            if (!s.hasMask)
            {
                card.Add(TfUi.Hint("A mask chooses where the layer shows: everywhere, on worn edges, in gaps, on top, or where you paint."));
                var row = TfUi.Row();
                row.Add(TfUi.Button("Add a mask", "Adds a mask that shows the whole layer. Then pick what it starts from, or paint on it.", () =>
                {
                    pt.RecordLayers("Add a mask");
                    L.s.hasMask = true;
                    L.s.mask = PaintMaskBase.ShowAll;
                    L.maskDirty = true;
                    pt.AfterLayersChange(false, true);
                }, TfButtonStyle.Normal, TfIcon.Shape));
                card.Add(row);
                return card;
            }
            var kinds = ((PaintMaskBase[])Enum.GetValues(typeof(PaintMaskBase))).ToList();
            card.Add(TfUi.Choice("Starts from", PaintPresets.Help(s.mask), kinds.Select(k => PaintPresets.Label(k)).ToList(), kinds.IndexOf(s.mask), i =>
            {
                pt.RecordLayers("Change mask");
                L.s.mask = kinds[i];
                L.maskDirty = true;
                pt.AfterLayersChange(false, true);
            }));
            if (PaintPresets.IsSmart(s.mask))
            {
                Action<string, Action> change = (label, set) =>
                {
                    pt.RecordLayers(label, label + key);
                    set();
                    L.maskDirty = true;
                    pt.AfterLayersChange(false);
                };
                card.Add(TfUi.Slider("Amount", "How much of the model the mask shows. More spreads the layer further.", 0f, 1f, s.amount, v => change("Change mask amount", () => L.s.amount = v)));
                card.Add(TfUi.Slider("Softness", "How gently the mask fades at its edge.", 0f, 1f, s.softness, v => change("Change mask softness", () => L.s.softness = v)));
                card.Add(TfUi.Slider("Breakup", "Breaks the mask's edge up with noise, so it looks natural.", 0f, 1f, s.breakup, v => change("Change mask breakup", () => L.s.breakup = v)));
                card.Add(TfUi.Slider("Breakup size (metres)", "How big the patches of the breakup are, in metres.", 0.01f, 2f, s.breakupSize, v => change("Change breakup size", () => L.s.breakupSize = v)));
                card.Add(TfUi.SliderInt("Seed", "Another pattern of the same kind.", 1, 99, s.seed, v => change("Change mask seed", () => L.s.seed = v)));
            }
            card.Add(TfUi.Toggle("Invert", "Shows the layer where the mask would hide it, and the other way round.", s.invert, on =>
            {
                pt.RecordLayers("Invert a mask");
                L.s.invert = on;
                L.maskDirty = true;
                pt.AfterLayersChange(false);
            }));
            card.Add(TfUi.Toggle("Paint on the mask", "The brush paints where the layer shows instead of colour: drag to show it, Shift + drag to hide it.", pt.onMask, on =>
            {
                pt.onMask = on;
                RebuildPage();
            }));
            var maskRow = TfUi.Row();
            maskRow.Add(TfUi.Button("Remove mask", "The layer shows everywhere again. Ctrl+Z brings the mask back.", () =>
            {
                pt.RecordLayers("Remove a mask");
                L.s.hasMask = false;
                pt.onMask = false;
                pt.AfterLayersChange(false, true);
            }, TfButtonStyle.Quiet, TfIcon.Cross));
            card.Add(maskRow);
            return card;
        }

        // ---------- saving and settings ----------

        VisualElement ModelPaintSaveSection(ModelPainting pt)
        {
            var section = new TfSection("modelpaint", "save", TfKind.Files, "Save for Unity", () => pt.unsaved ? "Not saved yet" : "Saved");
            var body = section.Body;
            body.Add(TfUi.Hint("Save writes " + pt.stem + "_BaseColor, _MetallicSmoothness, _Normal and, when something glows, _Emission into " + pt.folder +
                ", and puts them on the painted material " + pt.stem + ". The layers are kept beside them in a Layers~ folder, which Unity doesn't import, so you can open the painting again and change it."));
            body.Add(TfUi.Space(6));
            var row = TfUi.Row();
            TfUi.Add(row,
                TfUi.Button("Save", "Saves the texture set and the layers.", () => { status = pt.SaveTextures() + " " + pt.SaveLayers(); RebuildPage(); }, TfButtonStyle.Primary, TfIcon.Tick),
                TfUi.Button("Show the material", "Selects the painted material in the Project window.", () =>
                {
                    if (pt.material == null) return;
                    Selection.activeObject = pt.material;
                    EditorGUIUtility.PingObject(pt.material);
                }, TfButtonStyle.Quiet, TfIcon.Sphere),
                TfUi.Button("Go back to the save", "Throws away changes since the last save and opens the saved painting again.", () =>
                {
                    if (!ModelPainting.HasSaved(pt.target)) { status = "There is no saved painting yet."; return; }
                    if (pt.unsaved && !EditorUtility.DisplayDialog("Go back to the save", "Throw away the changes since the last save?", "Go back", "Cancel")) return;
                    var go = pt.target;
                    pt.Stop();
                    status = ModelPainting.Open(go);
                    RebuildPage();
                }, TfButtonStyle.Quiet, TfIcon.Arrow));
            body.Add(row);
            return section;
        }

        VisualElement ModelPaintSettingsSection(ModelPainting pt)
        {
            var section = new TfSection("modelpaint", "settings", TfKind.More, "Painting settings", () => "Bumps, edges and shade");
            var body = section.Body;
            body.Add(TfUi.Slider("Bump depth", "How deep painted height looks through the normal map.", 0f, 16f, pt.bumpDepth, v => { pt.bumpDepth = v; pt.Refresh(false); }));
            body.Add(TfUi.Space(6));
            body.Add(TfUi.Hint("Smart masks find worn edges, gaps and shade from the model's shape. Change how far they look, then press Work out the shape again."));
            float most = Mathf.Max(0.05f, pt.target.GetComponent<Renderer>() != null ? pt.target.GetComponent<Renderer>().bounds.size.magnitude * 0.3f : 1f);
            body.Add(TfUi.Slider("Edge width (metres)", "How wide worn edges and gaps reach.", Mathf.Min(pt.LeastEdgeWidth, most * 0.5f), most, pt.edgeWidth, v => pt.edgeWidth = v));
            body.Add(TfUi.Slider("Shade reach (metres)", "How far away parts of the model can shade a place.", Mathf.Min(pt.LeastEdgeWidth, most * 0.5f), most * 2f, pt.shadeReach, v => pt.shadeReach = v));
            var row = TfUi.Row();
            row.Add(TfUi.Button("Work out the shape again", "Works out the edges, gaps and shade again with these settings. Smart masks follow.", () =>
            {
                pt.BakeShape();
                pt.Refresh(true);
                status = "Worked out the edges, gaps and shade again.";
            }, TfButtonStyle.Normal, TfIcon.Sparkle));
            body.Add(row);
            return section;
        }
    }
}
