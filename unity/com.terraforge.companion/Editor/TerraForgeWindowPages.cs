using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using TerraForge.Look;
using UnityEditor;
using UnityEngine;
using UnityEngine.Rendering;

namespace TerraForge.EditorTools
{
    /// <summary>
    /// The left-hand page list, the step-by-step panel, and the pages that are not about the
    /// TerraForge scene's ground: Start here, Water, Look, Particle effects and Pictures.
    /// </summary>
    public partial class TerraForgeWindow
    {
        TextAsset waterFile;
        TextAsset effectFile;
        Vector2 tutorialScroll;

        static GUIStyle titleStyle, pageButton, pageButtonOn, groupLabel, stepStyle, tickStyle;

        static GUIStyle TitleStyle => titleStyle ?? (titleStyle = new GUIStyle(EditorStyles.boldLabel) { fontSize = 16, fixedHeight = 22 });

        static void MakeStyles()
        {
            if (pageButton != null) return;
            pageButton = new GUIStyle(EditorStyles.label)
            {
                padding = new RectOffset(10, 6, 4, 4),
                margin = new RectOffset(0, 0, 0, 0),
                fixedHeight = 22,
            };
            pageButtonOn = new GUIStyle(pageButton) { fontStyle = FontStyle.Bold };
            pageButtonOn.normal.textColor = EditorGUIUtility.isProSkin ? Color.white : Color.black;
            groupLabel = new GUIStyle(EditorStyles.miniBoldLabel) { padding = new RectOffset(8, 4, 8, 2) };
            stepStyle = new GUIStyle(EditorStyles.wordWrappedLabel) { richText = true };
            tickStyle = new GUIStyle(EditorStyles.label) { richText = true, fixedWidth = 18 };
        }

        // ---------- Page list ----------

        void Sidebar()
        {
            MakeStyles();
            using (new EditorGUILayout.VerticalScope(GUILayout.Width(SidebarWidth)))
            {
                sideScroll = EditorGUILayout.BeginScrollView(sideScroll, GUIStyle.none, GUI.skin.verticalScrollbar);
                foreach (var info in Pages)
                {
                    if (!string.IsNullOrEmpty(info.group))
                        GUILayout.Label(info.group, groupLabel);
                    else if (info.group == "")
                        EditorGUILayout.Space(10);
                    bool on = info.page == page;
                    Rect r = GUILayoutUtility.GetRect(new GUIContent(info.label), on ? pageButtonOn : pageButton, GUILayout.ExpandWidth(true));
                    if (on) EditorGUI.DrawRect(r, EditorGUIUtility.isProSkin ? new Color(0.24f, 0.37f, 0.59f) : new Color(0.67f, 0.78f, 0.95f));
                    if (GUI.Button(r, new GUIContent(info.label, info.tip), on ? pageButtonOn : pageButton))
                        GoTo(info.page);
                }
                GUILayout.FlexibleSpace();
                EditorGUILayout.EndScrollView();
            }
            // A thin line between the list and the page.
            Rect line = GUILayoutUtility.GetRect(1f, 1f, GUILayout.Width(1f), GUILayout.ExpandHeight(true));
            EditorGUI.DrawRect(line, new Color(0f, 0f, 0f, 0.25f));
            GUILayout.Space(6);
        }

        // ---------- Step by step ----------

        static bool ShowSteps
        {
            get => EditorPrefs.GetBool("TerraForge.ShowSteps", true);
            set => EditorPrefs.SetBool("TerraForge.ShowSteps", value);
        }

        void TutorialPanel(string heading)
        {
            var lines = Tutorials.Section(heading);
            using (new EditorGUILayout.HorizontalScope())
            {
                bool show = EditorGUILayout.Foldout(ShowSteps, new GUIContent("Step by step",
                    "How to do this, one step at a time. Fold it away once you know it; it stays folded on every page."), true);
                if (show != ShowSteps) ShowSteps = show;
                GUILayout.FlexibleSpace();
                if (GUILayout.Button(new GUIContent("Open the full guide", "Opens Tutorials.md, every tutorial in one file, in your text or Markdown viewer."), EditorStyles.miniButton, GUILayout.Width(120)))
                    Tutorials.OpenFile();
            }
            if (!ShowSteps) return;
            using (new EditorGUILayout.VerticalScope(EditorStyles.helpBox))
            {
                if (lines == null)
                {
                    EditorGUILayout.LabelField("The tutorial file (Documentation~/Tutorials.md in this package) was not found. "
                        + "It is in the TerraForge repository at unity/com.terraforge.companion/Documentation~/Tutorials.md.", EditorStyles.wordWrappedLabel);
                    return;
                }
                tutorialScroll = EditorGUILayout.BeginScrollView(tutorialScroll, GUILayout.MaxHeight(220));
                foreach (var line in lines)
                {
                    if (line.Length == 0) { EditorGUILayout.Space(4); continue; }
                    EditorGUILayout.LabelField(line, stepStyle);
                }
                EditorGUILayout.EndScrollView();
            }
        }

        // ---------- Start here ----------

        void StartPage(TerraForgeScene scene)
        {
            EditorGUILayout.LabelField("TerraForge Companion brings what you make in TerraForge into Unity so it looks the same: "
                + "the ground, objects, plants, sky and weather, water, painted looks, particle effects, pictures and models. "
                + "Each job has a page on the left, with its steps at the top.", EditorStyles.wordWrappedLabel);

            SampleBox(scene);

            Header("Is this project ready?");
            using (new EditorGUILayout.VerticalScope(EditorStyles.helpBox))
            {
                var urp = GraphicsSettings.currentRenderPipeline as UnityEngine.Rendering.Universal.UniversalRenderPipelineAsset;
                CheckRow(urp != null, "Uses the Universal Render Pipeline (URP)",
                    urp != null ? "URP asset: " + urp.name : "TerraForge's shaders need URP. Set up URP makes a URP asset and uses it.",
                    "Set up URP", "Makes a URP asset with the settings TerraForge needs and uses it. Edit > Undo takes it back.", RunSetup);

                bool linear = PlayerSettings.colorSpace == ColorSpace.Linear;
                CheckRow(linear, "Colour space is Linear",
                    linear ? "Colours match TerraForge." : "In Gamma, every colour comes out wrong.",
                    "Use Linear", "Sets Project Settings > Player > Color Space to Linear. Unity then imports the textures again.", UseLinear);

                if (urp != null)
                {
                    string depth = TerraForgeWater.DepthProblem();
                    CheckRow(depth == null, "Water can see the ground under it",
                        depth == null ? "Depth Texture and Opaque Texture are on." : "Not yet: " + depth,
                        "Fix", "Turns on Depth Texture and Opaque Texture and copies depth after opaque objects. Edit > Undo takes it back.", RunSetup);

                    bool feature = !SetupUrp.LookFeatureMissing();
                    CheckRow(feature, "Painted looks can draw",
                        feature ? "The TerraForge Look renderer feature is on." : "The URP renderer has no TerraForge Look feature yet.",
                        "Fix", "Adds the TerraForge Look renderer feature to the URP renderer. Edit > Undo takes it back.", RunSetup);
                }

                bool gltf = HasType("GLTFast.GltfImport");
                CheckRow(gltf, "glTFast is installed (for real models)",
                    gltf ? "Trees, rocks, characters and Library models come in as real meshes."
                         : "Optional. Without it, objects come in as simple stand-in shapes.",
                    "Install", "Adds the glTFast package (com.unity.cloud.gltfast) with the Package Manager.",
                    () => AddPackage("com.unity.cloud.gltfast"), optional: true);

                bool sprite = HasType("UnityEditor.U2D.Sprites.SpriteDataProviderFactories");
                CheckRow(sprite, "2D Sprite is installed (for sprite sheets)",
                    sprite ? "Sprite sheets from TerraForge are cut into frames."
                           : "Optional. Without it, a sprite sheet comes in as one picture.",
                    "Install", "Adds the 2D Sprite package (com.unity.2d.sprite) with the Package Manager.",
                    () => AddPackage("com.unity.2d.sprite"), optional: true);
            }

            Header("What is in this Unity scene");
            using (new EditorGUILayout.VerticalScope(EditorStyles.helpBox))
            {
                SceneRow(scene != null, "TerraForge ground, objects and plants", Page.Scene);
                SceneRow(WeatherBridge.Installed && WeatherBridge.FindInScene() != null, "Sky and weather", Page.SkyAndWeather);
                SceneRow(TerraForgeFind.All<TerraForgeWater>().Length > 0, "Water", Page.Water);
                SceneRow(TerraForgeFind.All<TerraForgeLook>().Length > 0, "Painted look", Page.Look);
            }

            Header("What do you want to do?");
            Job("Bring a TerraForge scene into Unity", "Ground, objects, plants and weather from TerraForge's export folder.", Page.Scene);
            Job("Change the sky and weather", "Time of day, clouds, fog, rain, snow and wind.", Page.SkyAndWeather);
            Job("Add lakes and rivers", "Water from TerraForge's water.json.", Page.Water);
            Job("Give the scene a painted look", "Ink on paper, Soft toon, Watercolour and more.", Page.Look);
            Job("Spread trees and rocks", "A brush that places objects on the ground.", Page.Objects);
            Job("Paint grass and plants", "A brush that paints how thick plants grow.", Page.Plants);
            Job("Paint the ground", "A brush for grass, dirt and rock colours.", Page.GroundPaint);
            Job("Build a particle effect", "Splashes, smoke and sparks from TerraForge's Effects tab.", Page.Effects);
            Job("Bring in pictures and sprite sheets", "From TerraForge's Render images tool.", Page.Pictures);
            Job("Bring in models from the Library", "Prefabs with detail levels, from Send to Unity.", Page.Library);
        }

        void SampleBox(TerraForgeScene scene)
        {
            Header("Try it with the sample scene");
            using (new EditorGUILayout.VerticalScope(EditorStyles.helpBox))
            {
                EditorGUILayout.LabelField(scene == null
                    ? "No TerraForge export yet? This package comes with a small sample scene: a hill, rocks, bushes, "
                      + "grass, flowers, a tall red post and morning weather. One press copies it into Assets and puts it in the open scene."
                    : "The sample scene is a small TerraForge export to practise on. Importing it replaces the TerraForge scene that is in the open Unity scene now.",
                    EditorStyles.wordWrappedLabel);
                if (GUILayout.Button(new GUIContent(scene == null ? "Import the sample scene" : "Import the sample scene again",
                        "Copies the sample into Assets/Samples/TerraForge Companion and imports it into the open Unity scene. Edit > Undo takes the import back."),
                        GUILayout.Height(30)))
                    status = ImportSampleScene();
            }
        }

        /// <summary>Copies the package's Test scene sample into Assets (if it isn't there yet) and imports it into the open scene.</summary>
        internal static string ImportSampleScene()
        {
            var existing = TerraForgeFind.All<TerraForgeScene>();
            if (existing.Length > 0 && !EditorUtility.DisplayDialog("Import the sample scene",
                    $"This replaces \"{existing[0].name}\" in the open Unity scene. Unsaved Unity changes to it are lost. Edit > Undo takes it back.",
                    "Replace it", "Cancel"))
                return "Nothing changed.";

            string folder = SampleFolder(out string error);
            if (folder == null) return error;

            var plan = SceneImporter.Plan(folder);
            if (!plan.CanImport)
                return "The sample scene could not be imported: " + string.Join(" ", plan.problems);
            var made = SceneImporter.Import(plan);
            Selection.activeGameObject = made.gameObject;
            if (SceneView.lastActiveSceneView != null) SceneView.lastActiveSceneView.FrameSelected();
            return $"Imported the sample scene from {folder}. Edit > Undo takes it back.";
        }

        [MenuItem("TerraForge/Import the sample scene", false, -18)]
        static void ImportSampleFromMenu()
        {
            Open();
            var w = GetWindow<TerraForgeWindow>();
            w.GoTo(Page.Start);
            w.status = ImportSampleScene();
        }

        const string PackageName = "com.terraforge.companion";
        const string SampleName = "Test scene";

        /// <summary>The project path of the imported sample, importing it first if needed. Null and a reason when it can't.</summary>
        static string SampleFolder(out string error)
        {
            error = null;
            try
            {
                foreach (var sample in UnityEditor.PackageManager.UI.Sample.FindByPackage(PackageName, null))
                {
                    if (sample.displayName != SampleName) continue;
                    if (!sample.isImported || !File.Exists(Path.Combine(sample.importPath, "scene.json")))
                        sample.Import(UnityEditor.PackageManager.UI.Sample.ImportOptions.OverridePreviousImports
                                      | UnityEditor.PackageManager.UI.Sample.ImportOptions.HideImportWindow);
                    AssetDatabase.Refresh();
                    if (File.Exists(Path.Combine(sample.importPath, "scene.json")))
                        return SceneImporter.StoredPath(sample.importPath);
                }
            }
            catch (Exception)
            {
                // Fall back to copying it by hand below.
            }

            // The package copied straight into Assets, or the Package Manager couldn't list the sample: copy it ourselves.
            string source = PackageRoot() is string root ? Path.Combine(root, "Samples~", "TestScene") : null;
            if (source == null || !Directory.Exists(source))
            {
                error = "The sample scene was not found in the TerraForge Companion package (Samples~/TestScene).";
                return null;
            }
            string target = "Assets/Samples/TerraForge Companion/" + SampleName;
            if (!File.Exists(Path.Combine(target, "scene.json")))
            {
                Directory.CreateDirectory(Path.GetDirectoryName(target));
                FileUtil.CopyFileOrDirectory(source, target);
                AssetDatabase.Refresh();
            }
            return target;
        }

        /// <summary>Full path of this package's folder, or null.</summary>
        internal static string PackageRoot()
        {
            var info = UnityEditor.PackageManager.PackageInfo.FindForAssembly(typeof(TerraForgeWindow).Assembly);
            if (info != null) return info.resolvedPath;
            // The package copied straight into Assets: find it from its editor assembly file.
            foreach (string guid in AssetDatabase.FindAssets("TerraForge.Companion.Editor"))
            {
                string asmdef = AssetDatabase.GUIDToAssetPath(guid);
                if (asmdef.EndsWith(".asmdef"))
                    return Path.GetDirectoryName(Path.GetDirectoryName(Path.GetFullPath(asmdef)));
            }
            return null;
        }

        void CheckRow(bool ok, string label, string detail, string fixLabel, string fixTip, Action fix, bool optional = false)
        {
            using (new EditorGUILayout.HorizontalScope())
            {
                string mark = ok ? "<color=#5FB760>✔</color>" : optional ? "<color=#A0A0A0>○</color>" : "<color=#E07A7A>✘</color>";
                GUILayout.Label(mark, tickStyle);
                using (new EditorGUILayout.VerticalScope())
                {
                    EditorGUILayout.LabelField(label, EditorStyles.boldLabel);
                    EditorGUILayout.LabelField(detail, EditorStyles.wordWrappedMiniLabel);
                }
                if (!ok && fix != null && GUILayout.Button(new GUIContent(fixLabel, fixTip), GUILayout.Width(80)))
                    fix();
            }
        }

        void SceneRow(bool has, string label, Page go)
        {
            using (new EditorGUILayout.HorizontalScope())
            {
                GUILayout.Label(has ? "<color=#5FB760>✔</color>" : "<color=#A0A0A0>○</color>", tickStyle);
                EditorGUILayout.LabelField(label + (has ? "" : ": not yet"));
                if (GUILayout.Button(new GUIContent(has ? "Open" : "Add", $"Go to the {Info(go).label} page."), EditorStyles.miniButton, GUILayout.Width(60)))
                    GoTo(go);
            }
        }

        void Job(string label, string detail, Page go)
        {
            if (GUILayout.Button(new GUIContent(label, detail), GUILayout.Height(24)))
                GoTo(go);
        }

        void RunSetup()
        {
            var changes = SetupUrp.Run();
            status = changes.Count == 0 ? "URP was already set up. Nothing changed." : string.Join(" ", changes) + " Edit > Undo takes it back.";
        }

        void UseLinear()
        {
            if (!EditorUtility.DisplayDialog("Use Linear colour space",
                    "Unity will import every texture in the project again, which can take a while in a big project. Go ahead?",
                    "Use Linear", "Cancel"))
                return;
            PlayerSettings.colorSpace = ColorSpace.Linear;
            status = "Colour space set to Linear.";
        }

        void AddPackage(string id)
        {
            UnityEditor.PackageManager.Client.Add(id);
            status = $"Asked the Package Manager to add {id}. Unity reloads when it is in.";
        }

        static bool HasType(string fullName)
        {
            foreach (var asm in AppDomain.CurrentDomain.GetAssemblies())
                if (asm.GetType(fullName, false) != null) return true;
            return false;
        }

        // ---------- Water ----------

        void WaterPage()
        {
            string depth = GraphicsSettings.currentRenderPipeline != null ? TerraForgeWater.DepthProblem() : "the project does not use URP.";
            if (depth != null)
            {
                Warning("The water can't see the ground under it yet: " + depth + " It will look flat.");
                if (GUILayout.Button(new GUIContent("Set up URP for water", "Turns on Depth Texture and Opaque Texture in the URP settings. Edit > Undo takes it back.")))
                    RunSetup();
            }

            var waters = TerraForgeFind.All<TerraForgeWater>();
            Header(waters.Length == 0 ? "Add water to this scene" : "Add more water");
            waterFile = (TextAsset)EditorGUILayout.ObjectField(new GUIContent("water.json",
                "The water.json from TerraForge's File > Export water for Unity. Copy it into Assets first, then drag it here."),
                waterFile, typeof(TextAsset), false);
            using (new EditorGUI.DisabledScope(waterFile == null))
            {
                if (GUILayout.Button(new GUIContent("Add this water to the scene", "Makes a TerraForge Water object with one child for each lake and river. Edit > Undo takes it back."), GUILayout.Height(26)))
                {
                    var go = new GameObject("TerraForge Water");
                    Undo.RegisterCreatedObjectUndo(go, "Add TerraForge water");
                    var water = go.AddComponent<TerraForgeWater>();
                    water.waterJson = waterFile;
                    water.Build();
                    Selection.activeGameObject = go;
                    status = $"Added {go.GetComponentsInChildren<TerraForgeWaterBody>().Length} lakes and rivers from {waterFile.name}.";
                }
            }
            if (waterFile == null)
                EditorGUILayout.LabelField("A TerraForge scene import adds its water by itself when the export has water.json.", EditorStyles.wordWrappedMiniLabel);

            foreach (var water in waters)
            {
                Header(water.name);
                using (new EditorGUILayout.HorizontalScope())
                {
                    EditorGUILayout.LabelField("From " + (water.waterJson != null ? water.waterJson.name : "no file"), EditorStyles.miniLabel);
                    if (GUILayout.Button(new GUIContent("Select", "Selects it in the Hierarchy."), EditorStyles.miniButtonLeft, GUILayout.Width(60)))
                        Selection.activeGameObject = water.gameObject;
                    using (new EditorGUI.DisabledScope(water.waterJson == null))
                        if (GUILayout.Button(new GUIContent("Build again", "Reads water.json again and remakes every lake and river. Changes you made to them here are lost."), EditorStyles.miniButtonRight, GUILayout.Width(80)))
                        {
                            water.Build();
                            status = $"Built {water.name} again from {water.waterJson.name}.";
                        }
                }
                foreach (var body in water.GetComponentsInChildren<TerraForgeWaterBody>(true))
                {
                    using (new EditorGUILayout.HorizontalScope())
                    {
                        EditorGUILayout.LabelField((body.isRiver ? "River: " : "Lake: ") + body.name, GUILayout.MinWidth(120));
                        int style = body.look.IsInk ? 1 : 0;
                        int picked = EditorGUILayout.Popup(style, new[] { "Realistic", "Ink" }, GUILayout.Width(90));
                        if (picked != style)
                        {
                            Undo.RecordObject(body, "Water style");
                            body.look.style = picked == 1 ? "ink" : "realistic";
                            body.Apply();
                            EditorUtility.SetDirty(body);
                        }
                        if (GUILayout.Button(new GUIContent("Edit", "Selects it so the Inspector shows its colours, waves and foam."), EditorStyles.miniButton, GUILayout.Width(50)))
                            Selection.activeGameObject = body.gameObject;
                    }
                }
            }

            Header("Ripples and stones in your game");
            EditorGUILayout.LabelField("Game code can drop and skip stones with TerraForgeRipples, for example "
                + "TerraForgeRipples.AddImpact(point, 0.6f). The step-by-step guide shows a full example.", EditorStyles.wordWrappedMiniLabel);
        }

        // ---------- Look ----------

        void LookPage()
        {
            if (GraphicsSettings.currentRenderPipeline == null || SetupUrp.LookFeatureMissing())
            {
                Warning("The URP renderer has no TerraForge Look feature yet, so outlines, hatching and paper won't draw.");
                if (GUILayout.Button(new GUIContent("Add the TerraForge Look feature", "Sets up URP for TerraForge, which adds the feature. Edit > Undo takes it back.")))
                    RunSetup();
            }

            var looks = TerraForgeFind.All<TerraForgeLook>();
            if (looks.Length == 0)
            {
                EditorGUILayout.LabelField("This Unity scene has no TerraForge Look yet.", EditorStyles.wordWrappedLabel);
                if (GUILayout.Button(new GUIContent("Add a look to this scene", "Makes a TerraForge Look object. It starts as Ink on paper. Edit > Undo takes it back."), GUILayout.Height(26)))
                {
                    var go = new GameObject("TerraForge Look");
                    Undo.RegisterCreatedObjectUndo(go, "Add TerraForge look");
                    go.AddComponent<TerraForgeLook>().Apply();
                    status = "Added a TerraForge Look (Ink on paper).";
                }
                return;
            }
            var look = looks[0];
            if (looks.Length > 1)
                Warning($"This scene has {looks.Length} TerraForge Looks; only one is used. Remove the others.");

            Header("Pick a look");
            EditorGUILayout.LabelField("Now: " + CurrentLookName(look), EditorStyles.miniLabel);
            var presets = (LookPreset[])Enum.GetValues(typeof(LookPreset));
            for (int i = 0; i < presets.Length; i += 2)
            {
                using (new EditorGUILayout.HorizontalScope())
                {
                    for (int j = i; j < Mathf.Min(i + 2, presets.Length); j++)
                    {
                        var preset = presets[j];
                        if (GUILayout.Button(new GUIContent(LookPresets.Label(preset), LookPresets.Help(preset)), GUILayout.Height(24)))
                        {
                            Undo.RecordObject(look, "Look: " + LookPresets.Label(preset));
                            look.UsePreset(preset);
                            EditorUtility.SetDirty(look);
                            status = $"Look set to {LookPresets.Label(preset)}. Edit > Undo takes it back.";
                            SceneView.RepaintAll();
                        }
                    }
                }
            }
            if (GUILayout.Button(new GUIContent("Load look.json from TerraForge…", "Pick a look.json from TerraForge's File > Export look for Unity.")))
            {
                string path = EditorUtility.OpenFilePanel("Load a TerraForge look", "", "json");
                if (!string.IsNullOrEmpty(path))
                {
                    Undo.RecordObject(look, "Load look.json");
                    look.LoadJson(File.ReadAllText(path));
                    EditorUtility.SetDirty(look);
                    status = $"Loaded {Path.GetFileName(path)}.";
                    SceneView.RepaintAll();
                }
            }

            Header("Compare");
            bool before = EditorGUILayout.Toggle(new GUIContent("Show before", "Shows the scene without the look, to compare."), look.showBefore);
            if (before != look.showBefore)
            {
                Undo.RecordObject(look, "Show before");
                look.showBefore = before;
                look.Apply();
                EditorUtility.SetDirty(look);
                SceneView.RepaintAll();
            }
            if (GUILayout.Button(new GUIContent("Select the look to change single settings", "Selects TerraForge Look so the Inspector shows every setting: light bands, outlines, hatching, paper.")))
                Selection.activeGameObject = look.gameObject;

            Header("Your own characters and props");
            EditorGUILayout.LabelField("Outlines, hatching and paper reach everything. For the light bands and colours too, "
                + "give your own materials the TerraForge/Look Lit shader (select the material, then pick the shader at the top of the Inspector). "
                + "Look Lit takes its light from TerraForge's sky and weather, so add those too.", EditorStyles.wordWrappedMiniLabel);
            if (WeatherBridge.Installed && WeatherBridge.FindInScene() == null && GUILayout.Button("Go to Sky and weather"))
                GoTo(Page.SkyAndWeather);
        }

        static string CurrentLookName(TerraForgeLook look)
        {
            if (look.settings == null) return "none";
            string json = look.settings.ToJson();
            foreach (LookPreset p in Enum.GetValues(typeof(LookPreset)))
                if (LookPresets.Settings(p).ToJson() == json) return LookPresets.Label(p);
            return "your own settings";
        }

        // ---------- Particle effects ----------

        void EffectsPage()
        {
            effectFile = (TextAsset)EditorGUILayout.ObjectField(new GUIContent("Effect file",
                "The <name>.effect.json from TerraForge's File > Export effect for Unity. Copy the whole exported folder into Assets first."),
                effectFile, typeof(TextAsset), false);
            string path = effectFile != null ? AssetDatabase.GetAssetPath(effectFile) : null;
            bool valid = path != null && path.EndsWith(EffectFile.Extension, StringComparison.OrdinalIgnoreCase);
            if (effectFile != null && !valid)
                Warning("That file is not a TerraForge effect. Pick the one ending in " + EffectFile.Extension + ".");
            using (new EditorGUI.DisabledScope(!valid))
            {
                if (GUILayout.Button(new GUIContent("Build the particle effect", "Makes a prefab of Particle Systems next to the file. Building again replaces it."), GUILayout.Height(26)))
                {
                    try
                    {
                        var prefab = EffectImportMenu.Build(path);
                        Selection.activeObject = prefab;
                        EditorGUIUtility.PingObject(prefab);
                        status = $"Built {prefab.name}. Drag it into the scene to see it.";
                    }
                    catch (Exception e)
                    {
                        status = "The effect could not be built: " + e.Message;
                    }
                }
            }
            EditorGUILayout.LabelField("You can also right-click the file in the Project window and choose TerraForge > Build particle effect.", EditorStyles.wordWrappedMiniLabel);
        }

        // ---------- Pictures ----------

        void PicturesPage()
        {
            var lists = AssetDatabase.FindAssets("terraforge-images").Select(AssetDatabase.GUIDToAssetPath)
                .Where(p => p.EndsWith("terraforge-images.json", StringComparison.OrdinalIgnoreCase)).ToList();
            Header(lists.Count == 0 ? "No TerraForge pictures in this project yet" : "TerraForge picture folders in this project");
            foreach (var list in lists)
            {
                using (new EditorGUILayout.HorizontalScope())
                {
                    string folder = Path.GetDirectoryName(list).Replace('\\', '/');
                    EditorGUILayout.LabelField(folder, EditorStyles.wordWrappedLabel);
                    if (GUILayout.Button(new GUIContent("Show", "Shows the folder in the Project window."), EditorStyles.miniButtonLeft, GUILayout.Width(50)))
                        EditorGUIUtility.PingObject(AssetDatabase.LoadAssetAtPath<DefaultAsset>(folder));
                    if (GUILayout.Button(new GUIContent("Set up again", "Imports the folder again, so every picture gets TerraForge's settings back."), EditorStyles.miniButtonRight, GUILayout.Width(90)))
                    {
                        AssetDatabase.ImportAsset(folder, ImportAssetOptions.ImportRecursive | ImportAssetOptions.ForceUpdate);
                        status = $"Imported {folder} again.";
                    }
                }
            }
            if (!HasType("UnityEditor.U2D.Sprites.SpriteDataProviderFactories"))
            {
                EditorGUILayout.LabelField("Sprite sheets need the 2D Sprite package to be cut into frames.", EditorStyles.wordWrappedMiniLabel);
                if (GUILayout.Button("Install 2D Sprite")) AddPackage("com.unity.2d.sprite");
            }
        }
    }

    /// <summary>
    /// Reads Documentation~/Tutorials.md from this package. Each "## " heading is one tutorial,
    /// shown on the window page with the same name. Unity doesn't import folders ending in ~, so
    /// the file is read straight from disk.
    /// </summary>
    static class Tutorials
    {
        static Dictionary<string, List<string>> sections;
        static DateTime readTime;

        public static string FilePath =>
            TerraForgeWindow.PackageRoot() is string root ? Path.Combine(root, "Documentation~", "Tutorials.md") : null;

        public static void OpenFile()
        {
            string path = FilePath;
            if (path != null && File.Exists(path)) EditorUtility.OpenWithDefaultApp(path);
            else EditorUtility.DisplayDialog("TerraForge tutorials", "Tutorials.md was not found in this package.", "OK");
        }

        /// <summary>The lines of one tutorial, made ready for a rich-text label, or null.</summary>
        public static List<string> Section(string heading)
        {
            Load();
            return sections != null && sections.TryGetValue(heading, out var lines) ? lines : null;
        }

        static void Load()
        {
            string path = FilePath;
            if (path == null || !File.Exists(path)) { sections = null; return; }
            var time = File.GetLastWriteTimeUtc(path);
            if (sections != null && time == readTime) return;
            readTime = time;
            sections = new Dictionary<string, List<string>>();
            List<string> current = null;
            bool inCode = false;
            foreach (string raw in File.ReadAllLines(path))
            {
                if (raw.TrimStart().StartsWith("```"))
                {
                    inCode = !inCode;
                    continue;
                }
                if (inCode)
                {
                    current?.Add("      " + raw.TrimEnd());
                    continue;
                }
                if (raw.StartsWith("## "))
                {
                    current = new List<string>();
                    sections[raw.Substring(3).Trim()] = current;
                    continue;
                }
                if (current == null || raw.StartsWith("# ")) continue;
                string line = raw.TrimEnd();
                if (line.StartsWith("### "))
                {
                    if (current.Count > 0 && current[current.Count - 1].Length > 0) current.Add("");
                    current.Add("<b>" + Inline(line.Substring(4)) + "</b>");
                    continue;
                }
                // A wrapped line carries on the line before it.
                bool continues = line.StartsWith("   ") && !line.TrimStart().StartsWith("- ")
                    && current.Count > 0 && current[current.Count - 1].Length > 0;
                if (continues)
                {
                    current[current.Count - 1] += " " + Inline(line.Trim());
                    continue;
                }
                if (line.TrimStart().StartsWith("- "))
                    line = (line.StartsWith(" ") ? "      •  " : "•  ") + line.TrimStart().Substring(2);
                if (line.Length > 0 && current.Count > 0 && current[current.Count - 1].Length > 0
                    && !char.IsDigit(line[0]) && !line.TrimStart().StartsWith("•") && !IsListItem(current[current.Count - 1]))
                {
                    current[current.Count - 1] += " " + Inline(line);
                    continue;
                }
                if (line.Length == 0 && (current.Count == 0 || current[current.Count - 1].Length == 0)) continue;
                current.Add(Inline(line));
            }
            foreach (var list in sections.Values)
            {
                while (list.Count > 0 && list[0].Length == 0) list.RemoveAt(0);
                while (list.Count > 0 && list[list.Count - 1].Length == 0) list.RemoveAt(list.Count - 1);
            }
        }

        static bool IsListItem(string line) => line.TrimStart().StartsWith("•") || line.StartsWith("      ") || (line.Length > 1 && char.IsDigit(line[0]));

        /// <summary>**bold** to bold, `code` to italics, [text](link) to text.</summary>
        static string Inline(string s)
        {
            s = System.Text.RegularExpressions.Regex.Replace(s, @"\[([^\]]+)\]\([^)]+\)", "$1");
            s = System.Text.RegularExpressions.Regex.Replace(s, @"\*\*([^*]+)\*\*", "<b>$1</b>");
            s = System.Text.RegularExpressions.Regex.Replace(s, @"`([^`]+)`", "<i>$1</i>");
            return s;
        }
    }
}
