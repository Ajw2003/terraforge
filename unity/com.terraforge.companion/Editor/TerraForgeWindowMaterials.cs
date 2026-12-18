using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using UnityEditor;
using UnityEditor.UIElements;
using UnityEngine;
using UnityEngine.Rendering;
using UnityEngine.UIElements;

namespace TerraForge.EditorTools
{
    /// <summary>
    /// The Materials page: make a material from TerraForge's presets, change it with the app's
    /// words (surface, lighting, roughness, metal, glow), see it on a ball, and use it on the
    /// selection. Works on Unity's URP Lit shader and on TerraForge's Look Lit shader.
    /// </summary>
    public partial class TerraForgeWindow
    {
        const string MaterialsFolder = "Assets/TerraForge/Materials";
        const string LitShader = "Universal Render Pipeline/Lit";
        const string PaintedShader = "TerraForge/Look Lit";

        Material editMaterial;
        string newMaterialName = "New material";
        int newMaterialLighting;
        bool useOnEveryOfKind = true;

        enum Surface { Solid, SeeThrough, CutOut }

        string MaterialsSignature() =>
            (editMaterial != null ? AssetDatabase.GetAssetPath(editMaterial) + "|" + editMaterial.shader.name : "none")
            + "|" + (AssetDatabase.IsValidFolder("Assets/TerraForge") ? AssetDatabase.FindAssets("t:Material", new[] { "Assets/TerraForge" }).Length : 0);

        static Material MaterialFromSelection()
        {
            if (Selection.activeObject is Material m) return m;
            var go = Selection.activeGameObject;
            if (go == null) return null;
            var r = go.GetComponentInChildren<Renderer>();
            return r != null ? r.sharedMaterial : null;
        }

        VisualElement MaterialsPage()
        {
            var p = TfUi.Pal;
            var page = new VisualElement();
            if (editMaterial == null) editMaterial = MaterialFromSelection();

            // ---- make a material ----
            var make = TfUi.Card();
            make.Add(TfUi.Text("Make a material", TfUi.HeadingSize, p.text, bold: true));
            make.Add(TfUi.Hint("Pick a preset to start from. Every setting can be changed afterwards. The material and its picture go in Assets/TerraForge/Materials."));
            make.Add(TfUi.Space(4));
            var nameField = new TextField("Name") { value = newMaterialName, tooltip = "The new material's name." };
            nameField.RegisterValueChangedCallback(e => newMaterialName = e.newValue);
            make.Add(nameField);
            make.Add(TfUi.Choice("Lighting", "Lit: lit by the sun and sky like Unity's Lit shader, right for most things. Painted: TerraForge's Look Lit shader, which follows the scene's painted look.",
                new List<string> { "Lit", "Painted" }, newMaterialLighting, i => newMaterialLighting = i));
            make.Add(TfUi.Space(4));
            var tiles = new VisualElement { style = { flexDirection = FlexDirection.Row, flexWrap = Wrap.Wrap } };
            foreach (TexturePreset preset in Enum.GetValues(typeof(TexturePreset)))
            {
                var pr = preset;
                var b = TfUi.Button(TextureMaker.Label(pr), TextureMaker.Help(pr) + " Makes the material and selects it for changing below.", () =>
                {
                    status = MakeMaterial(pr);
                    RebuildPage();
                }, TfButtonStyle.Normal, pr == TexturePreset.Blank ? TfIcon.Circle : TfIcon.Picture);
                b.style.width = new Length(23, LengthUnit.Percent);
                b.style.flexGrow = 1;
                b.style.minHeight = 30f;
                TfUi.Margin(b, 0, 6, 6, 0);
                tiles.Add(b);
            }
            make.Add(tiles);
            page.Add(make);
            page.Add(TfUi.Space(6));

            // ---- the material being changed ----
            var editBox = new VisualElement();
            page.Add(editBox);
            void FillEdit()
            {
                editBox.Clear();
                if (editMaterial == null)
                {
                    editBox.Add(TfUi.Notice("Select an object or a material to change its material here, or make one above.", TfNotice.Info));
                    editBox.Add(TfUi.Space(6));
                    return;
                }
                editBox.Add(MaterialEditorCard(editMaterial));
            }
            FillEdit();
            Action onSelection = () =>
            {
                var m = MaterialFromSelection();
                if (m == null || m == editMaterial) return;
                editMaterial = m;
                FillEdit();
                pageSignature = PageSignature();
            };
            Selection.selectionChanged += onSelection;
            page.RegisterCallback<DetachFromPanelEvent>(_ => Selection.selectionChanged -= onSelection);

            page.Add(MaterialLibrarySection(page, m => { editMaterial = m; FillEdit(); pageSignature = PageSignature(); }));

            var nodes = new TfSection("materials", "nodes", TfKind.Links, "Your own node materials", () => "Unity's Shader Graph");
            nodes.Body.Add(TfUi.Hint("TerraForge's node editor matches Unity's Shader Graph. Make one with Assets > Create > Shader Graph > URP > Lit Shader Graph, open it, add nodes, then make a material from it. TerraForge materials exported from the app come in on the Objects page."));
            var row = TfUi.Row();
            TfUi.Add(row,
                TfUi.Button("Go to Objects", "The page that brings in materials from TerraForge's objects export.", () => GoTo(Page.Objects), TfButtonStyle.Quiet, TfIcon.Tree));
            nodes.Body.Add(row);
            page.Add(nodes);
            return page;
        }

        string MakeMaterial(TexturePreset preset)
        {
            EnsureFolder(MaterialsFolder);
            string shaderName = newMaterialLighting == 1 ? PaintedShader : LitShader;
            Shader shader = Shader.Find(shaderName);
            if (shader == null)
                return newMaterialLighting == 1 ? "TerraForge's Look Lit shader did not load. Check the Console for shader errors." : "URP's Lit shader was not found. Set up URP on the Start here page first.";
            string name = string.IsNullOrWhiteSpace(newMaterialName) || newMaterialName == "New material" ? TextureMaker.Label(preset) : newMaterialName.Trim();
            string matPath = AssetDatabase.GenerateUniqueAssetPath($"{MaterialsFolder}/{Safe(name)}.mat");
            var mat = new Material(shader) { name = Path.GetFileNameWithoutExtension(matPath) };
            Texture2D picture = null;
            var made = TextureMaker.Make(preset);
            if (made != null)
            {
                EnsureFolder(MaterialsFolder + "/Textures");
                string texPath = AssetDatabase.GenerateUniqueAssetPath($"{MaterialsFolder}/Textures/{Safe(name)}.png");
                File.WriteAllBytes(SceneImporter.FullPath(texPath), made.EncodeToPNG());
                UnityEngine.Object.DestroyImmediate(made);
                AssetDatabase.ImportAsset(texPath, ImportAssetOptions.ForceSynchronousImport);
                picture = AssetDatabase.LoadAssetAtPath<Texture2D>(texPath);
            }
            if (mat.HasProperty("_BaseMap")) mat.SetTexture("_BaseMap", picture);
            if (mat.HasProperty("_BaseColor")) mat.SetColor("_BaseColor", Color.white);
            if (mat.HasProperty("_Smoothness")) mat.SetFloat("_Smoothness", 1f - TextureMaker.Roughness(preset));
            if (mat.HasProperty("_Metallic")) mat.SetFloat("_Metallic", 0f);
            mat.enableInstancing = true;
            AssetDatabase.CreateAsset(mat, matPath);
            editMaterial = mat;
            return $"Made the material {mat.name}. Change it below, then press Use on the selection.";
        }

        VisualElement MaterialEditorCard(Material mat)
        {
            string path = AssetDatabase.GetAssetPath(mat);
            bool editable = !string.IsNullOrEmpty(path) && path.StartsWith("Assets/") && path.EndsWith(".mat");
            bool lit = mat.shader != null && mat.shader.name == LitShader;
            bool painted = mat.shader != null && mat.shader.name == PaintedShader;
            var section = new TfSection("materials", "edit", TfKind.Look, "Material: " + mat.name,
                () => (lit ? "Lit" : painted ? "Painted" : mat.shader != null ? mat.shader.name : "no shader") + (editable ? "" : ", read only"), true);
            var body = section.Body;

            // A ball showing the material, drawn by Unity's own material preview.
            UnityEditor.Editor preview = UnityEditor.Editor.CreateEditor(mat);
            var ball = TfUi.Imgui(() =>
            {
                if (preview == null || preview.target == null) return;
                Rect r = GUILayoutUtility.GetRect(10f, 160f, GUILayout.ExpandWidth(true));
                preview.OnInteractivePreviewGUI(r, GUIStyle.none);
            });
            ball.style.height = 160f;
            ball.style.marginBottom = 6f;
            ball.tooltip = "Drag to turn the preview.";
            ball.RegisterCallback<DetachFromPanelEvent>(_ => { if (preview != null) UnityEngine.Object.DestroyImmediate(preview); preview = null; });
            body.Add(ball);

            if (!editable)
            {
                body.Add(TfUi.Notice("This material is built into Unity, a package or a model file, so it can't be changed here. Make a material above, or copy this one into the project.", TfNotice.Info,
                    TfUi.Button("Copy into the project", "Makes a copy in Assets/TerraForge/Materials that you can change.", () =>
                    {
                        EnsureFolder(MaterialsFolder);
                        var copy = new Material(mat) { name = mat.name };
                        string to = AssetDatabase.GenerateUniqueAssetPath($"{MaterialsFolder}/{Safe(mat.name)}.mat");
                        AssetDatabase.CreateAsset(copy, to);
                        editMaterial = copy;
                        status = $"Copied {mat.name} to {to}.";
                        RebuildPage();
                    }, TfButtonStyle.Quiet)));
                return section;
            }

            void Change(string what, Action apply)
            {
                Undo.RecordObject(mat, "Change " + what);
                apply();
                EditorUtility.SetDirty(mat);
                section.Refresh();
            }

            var name = new TextField("Name") { value = mat.name, isDelayed = true, tooltip = "The material's name. Press Enter to keep it." };
            name.RegisterValueChangedCallback(e =>
            {
                string n = e.newValue.Trim();
                if (n.Length == 0 || n == mat.name) return;
                string err = AssetDatabase.RenameAsset(path, Safe(n));
                status = string.IsNullOrEmpty(err) ? $"Renamed the material to {n}." : "The material could not be renamed: " + err;
                RebuildPage();
            });
            body.Add(name);

            if (lit || painted)
                body.Add(TfUi.Choice("Lighting", "Lit: lit by the sun and sky like Unity's Lit shader. Painted: TerraForge's Look Lit shader, which follows the scene's painted look.",
                    new List<string> { "Lit", "Painted" }, painted ? 1 : 0, i =>
                    {
                        Shader s = Shader.Find(i == 1 ? PaintedShader : LitShader);
                        if (s == null) { status = "That shader did not load. Check the Console for shader errors."; return; }
                        Change("lighting", () => mat.shader = s);
                        RebuildPage();
                    }));
            else
            {
                body.Add(TfUi.Notice($"This material uses the {mat.shader.name} shader. Its settings are in Unity's Inspector.", TfNotice.Info,
                    TfUi.Button("Show in the Inspector", "Selects the material so the Inspector shows it.", () => Selection.activeObject = mat, TfButtonStyle.Quiet)));
                body.Add(UseOnSelectionRow(mat));
                return section;
            }

            if (mat.HasProperty("_BaseColor"))
            {
                var colour = new ColorField("Base colour") { value = mat.GetColor("_BaseColor"), showAlpha = false, tooltip = "The main colour. With a picture, the picture is tinted by it." };
                colour.RegisterValueChangedCallback(e => Change("base colour", () =>
                {
                    Color c = e.newValue;
                    c.a = mat.GetColor("_BaseColor").a;
                    mat.SetColor("_BaseColor", c);
                }));
                body.Add(colour);
            }
            if (mat.HasProperty("_BaseMap"))
            {
                body.Add(TfUi.Object<Texture2D>("Colour picture", "A picture laid over the surface. Leave empty for a plain colour.", mat.GetTexture("_BaseMap") as Texture2D,
                    t => Change("colour picture", () => mat.SetTexture("_BaseMap", t))));
                body.Add(TfUi.Slider("Picture repeats", "How many times the picture repeats across the surface's texture coordinates. Box-mapped TerraForge objects use metres instead.", 0.1f, 50f, mat.GetTextureScale("_BaseMap").x,
                    v => Change("picture repeats", () => mat.SetTextureScale("_BaseMap", new Vector2(v, v)))));
            }

            if (lit)
            {
                Surface surface = mat.GetFloat("_Surface") > 0.5f ? Surface.SeeThrough : mat.GetFloat("_AlphaClip") > 0.5f ? Surface.CutOut : Surface.Solid;
                var opacity = TfUi.Slider("Opacity", "How solid it is. 1 is fully solid, 0 is invisible.", 0f, 1f, mat.GetColor("_BaseColor").a,
                    v => Change("opacity", () => { var c = mat.GetColor("_BaseColor"); c.a = v; mat.SetColor("_BaseColor", c); }));
                var cutoff = TfUi.Slider("Cut-out level", "Points less solid than this are gone, the rest are fully solid.", 0f, 1f, mat.GetFloat("_Cutoff"),
                    v => Change("cut-out level", () => mat.SetFloat("_Cutoff", v)));
                void ShowSurface(Surface s) { Visible(opacity, s != Surface.Solid); Visible(cutoff, s == Surface.CutOut); }
                body.Add(TfUi.Choice("Surface", "Solid: fully solid, the fastest. See-through: blends with what is behind, for glass and water. Cut out: each point is solid or gone, for leaves and fences.",
                    new List<string> { "Solid", "See-through", "Cut out" }, (int)surface, i =>
                    {
                        Change("surface", () => SetSurface(mat, (Surface)i));
                        ShowSurface((Surface)i);
                    }));
                body.Add(opacity);
                body.Add(cutoff);
                ShowSurface(surface);
                body.Add(TfUi.Slider("Roughness", "0 is shiny like polished stone, 1 is fully matte like chalk.", 0f, 1f, 1f - mat.GetFloat("_Smoothness"),
                    v => Change("roughness", () => mat.SetFloat("_Smoothness", 1f - v))));
                body.Add(TfUi.Slider("Metal", "0 for most things. 1 for bare metal, which takes its colour from the sky around it.", 0f, 1f, mat.GetFloat("_Metallic"),
                    v => Change("metal", () => mat.SetFloat("_Metallic", v))));
                body.Add(TfUi.Object<Texture2D>("Bumps picture (normal map)", "A normal map that gives small bumps without more faces.", mat.GetTexture("_BumpMap") as Texture2D, t => Change("bumps", () =>
                {
                    mat.SetTexture("_BumpMap", t);
                    if (t != null) mat.EnableKeyword("_NORMALMAP"); else mat.DisableKeyword("_NORMALMAP");
                })));
                body.Add(TfUi.Slider("Bump strength", "How strong the bumps look.", 0f, 2f, mat.GetFloat("_BumpScale"), v => Change("bump strength", () => mat.SetFloat("_BumpScale", v))));
                Color glow = mat.GetColor("_EmissionColor");
                var glowField = new ColorField("Glow") { value = glow, showAlpha = false, hdr = true, tooltip = "Light the surface gives off by itself. Black is none." };
                glowField.RegisterValueChangedCallback(e => Change("glow", () =>
                {
                    mat.SetColor("_EmissionColor", e.newValue);
                    bool on = e.newValue.maxColorComponent > 0.001f;
                    if (on) mat.EnableKeyword("_EMISSION"); else mat.DisableKeyword("_EMISSION");
                    mat.globalIlluminationFlags = on ? MaterialGlobalIlluminationFlags.RealtimeEmissive : MaterialGlobalIlluminationFlags.EmissiveIsBlack;
                }));
                body.Add(glowField);
            }
            if (mat.HasProperty("_Cull"))
                body.Add(TfUi.Toggle("Draw both sides", "On: the back of each face is drawn too, for leaves and thin walls.", mat.GetFloat("_Cull") < 0.5f,
                    v => Change("sides", () => mat.SetFloat("_Cull", v ? 0f : 2f))));

            body.Add(TfUi.Space(6));
            body.Add(UseOnSelectionRow(mat));
            return section;
        }

        VisualElement UseOnSelectionRow(Material mat)
        {
            var box = new VisualElement();
            box.Add(TfUi.Toggle("Also every object of the same kind", "For TerraForge objects: puts it on every object of that kind, and on new ones the Objects brush places.", useOnEveryOfKind, v => useOnEveryOfKind = v));
            var row = TfUi.Row();
            TfUi.Add(row,
                TfUi.Button("Use on the selection", "Puts this material on every part of the selected objects. You can undo this.", () => status = UseOnSelection(mat), TfButtonStyle.Primary, TfIcon.Tick),
                TfUi.Button("Show in Project", "Shows the material file in the Project window.", () => EditorGUIUtility.PingObject(mat), TfButtonStyle.Quiet, TfIcon.Search));
            box.Add(row);
            return box;
        }

        string UseOnSelection(Material mat)
        {
            var picked = Selection.gameObjects;
            if (picked.Length == 0) return "Nothing is selected. Click objects in the Scene view or the Hierarchy first.";
            var scene = CurrentScene();
            Undo.IncrementCurrentGroup();
            int group = Undo.GetCurrentGroup(), count = 0;
            var kinds = new HashSet<string>();
            foreach (var go in picked)
            {
                var tfo = go.GetComponent<TerraForgeObject>();
                if (useOnEveryOfKind && tfo != null && scene != null)
                {
                    if (kinds.Add(tfo.asset)) count += MaterialImporter.Assign(scene, tfo.asset, mat);
                    continue;
                }
                MaterialImporter.PutOn(go, mat, undo: true);
                count++;
            }
            Undo.CollapseUndoOperations(group);
            Undo.SetCurrentGroupName("Use material " + mat.name);
            return $"Put {mat.name} on {count} {(count == 1 ? "object" : "objects")}. You can undo this.";
        }

        /// <summary>URP Lit's surface settings, set the way URP's own material editor sets them.</summary>
        static void SetSurface(Material mat, Surface s)
        {
            bool see = s == Surface.SeeThrough, cut = s == Surface.CutOut;
            void F(string prop, float v) { if (mat.HasProperty(prop)) mat.SetFloat(prop, v); }
            F("_Surface", see ? 1f : 0f);
            F("_AlphaClip", cut ? 1f : 0f);
            F("_Blend", 0f);
            F("_SrcBlend", see ? (float)UnityEngine.Rendering.BlendMode.SrcAlpha : (float)UnityEngine.Rendering.BlendMode.One);
            F("_DstBlend", see ? (float)UnityEngine.Rendering.BlendMode.OneMinusSrcAlpha : (float)UnityEngine.Rendering.BlendMode.Zero);
            F("_SrcBlendAlpha", (float)UnityEngine.Rendering.BlendMode.One);
            F("_DstBlendAlpha", see ? (float)UnityEngine.Rendering.BlendMode.OneMinusSrcAlpha : (float)UnityEngine.Rendering.BlendMode.Zero);
            F("_ZWrite", see ? 0f : 1f);
            if (see) mat.EnableKeyword("_SURFACE_TYPE_TRANSPARENT"); else mat.DisableKeyword("_SURFACE_TYPE_TRANSPARENT");
            if (cut) mat.EnableKeyword("_ALPHATEST_ON"); else mat.DisableKeyword("_ALPHATEST_ON");
            mat.SetOverrideTag("RenderType", see ? "Transparent" : cut ? "TransparentCutout" : "Opaque");
            mat.renderQueue = see ? (int)RenderQueue.Transparent : cut ? (int)RenderQueue.AlphaTest : (int)RenderQueue.Geometry;
            mat.SetShaderPassEnabled("DepthOnly", !see);
            mat.SetShaderPassEnabled("ShadowCaster", !see);
        }

        VisualElement MaterialLibrarySection(VisualElement page, Action<Material> pick)
        {
            var found = AssetDatabase.IsValidFolder("Assets/TerraForge")
                ? AssetDatabase.FindAssets("t:Material", new[] { "Assets/TerraForge" }).Select(g => AssetDatabase.LoadAssetAtPath<Material>(AssetDatabase.GUIDToAssetPath(g))).Where(m => m != null).OrderBy(m => m.name).ToList()
                : new List<Material>();
            var section = new TfSection("materials", "library", TfKind.Parts, "TerraForge materials in this project",
                () => found.Count == 0 ? "None yet" : $"{found.Count} materials");
            if (found.Count == 0)
            {
                section.Body.Add(TfUi.Hint("Materials you make here, and ones from TerraForge exports, are listed here."));
                return section;
            }
            section.Body.Add(TfUi.Hint("Click one to change it above."));
            var grid = new VisualElement { style = { flexDirection = FlexDirection.Row, flexWrap = Wrap.Wrap } };
            var waiting = new List<(Image image, Material mat)>();
            foreach (var m in found.Take(60))
            {
                var mat = m;
                var tile = new VisualElement { tooltip = $"{mat.name} ({AssetDatabase.GetAssetPath(mat)})" };
                tile.style.width = 76f;
                TfUi.Margin(tile, 0, 6, 6, 0);
                TfUi.Round(tile, 6);
                TfUi.Pad(tile, 4);
                TfUi.Border(tile, mat == editMaterial ? TfUi.Pal.accent : TfUi.Pal.border, mat == editMaterial ? 2f : 1f);
                var image = new Image { scaleMode = ScaleMode.ScaleToFit };
                image.style.width = 66f; image.style.height = 66f;
                image.image = AssetPreview.GetAssetPreview(mat) ?? AssetPreview.GetMiniThumbnail(mat);
                if (AssetPreview.GetAssetPreview(mat) == null) waiting.Add((image, mat));
                var label = TfUi.Text(mat.name, TfUi.SmallSize, TfUi.Pal.text2, wrap: false);
                label.style.overflow = Overflow.Hidden;
                label.style.unityTextAlign = TextAnchor.MiddleCenter;
                tile.Add(image);
                tile.Add(label);
                tile.RegisterCallback<ClickEvent>(_ => pick(mat));
                tile.RegisterCallback<PointerEnterEvent>(_ => tile.style.backgroundColor = TfUi.Pal.hover);
                tile.RegisterCallback<PointerLeaveEvent>(_ => tile.style.backgroundColor = Color.clear);
                grid.Add(tile);
            }
            section.Body.Add(grid);
            if (found.Count > 60) section.Body.Add(TfUi.Hint($"Showing 60 of {found.Count}. The rest are in Assets/TerraForge in the Project window."));
            // Unity draws previews in the background: put each in place once it is ready.
            page.schedule.Execute(() =>
            {
                for (int i = waiting.Count - 1; i >= 0; i--)
                {
                    var preview = AssetPreview.GetAssetPreview(waiting[i].mat);
                    if (preview == null) continue;
                    waiting[i].image.image = preview;
                    waiting.RemoveAt(i);
                }
            }).Every(300);
            return section;
        }
    }
}
