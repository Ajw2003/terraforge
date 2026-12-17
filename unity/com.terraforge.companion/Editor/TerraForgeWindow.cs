using System.Collections.Generic;
using System.IO;
using System.Linq;
using UnityEditor;
using UnityEngine;

namespace TerraForge.EditorTools
{
    /// <summary>Messages that would otherwise be pop-ups. They wait in the window's Notices list.</summary>
    public static class TerraForgeNotices
    {
        public static readonly List<string> Items = new List<string>();
        public static void Add(string text)
        {
            if (!Items.Contains(text)) Items.Add(text);
        }
    }

    /// <summary>
    /// Window > TerraForge. One window with a fixed layout: tabs along the top (they never move),
    /// a one-line guide, the settings for the tab (simple first, more under "More settings"),
    /// and a status line at the bottom that keeps the last thing that happened.
    /// </summary>
    public class TerraForgeWindow : EditorWindow
    {
        // New tabs go at the end, so the tabs people know never move.
        enum Tab { Scene, SkyAndWeather, Objects, Plants, GroundPaint, Settings, Library }

        static readonly GUIContent[] TabLabels =
        {
            new GUIContent("Scene", "Bring a TerraForge export into Unity, and save your Unity changes back."),
            new GUIContent("Sky and weather", "Time of day, clouds, fog, rain, snow and wind, as in TerraForge."),
            new GUIContent("Objects", "Spread or remove objects (trees, rocks) with a brush in the Scene view."),
            new GUIContent("Plants", "Paint grass and small plants on or off with a brush in the Scene view."),
            new GUIContent("Ground paint", "Paint the ground's colour layers (grass, dirt, rock) with a brush."),
            new GUIContent("Settings", "Reduce motion and other settings for this window."),
            new GUIContent("Library", "Models sent from TerraForge's Library, made into prefabs with detail levels (LOD Group)."),
        };

        static readonly string[] Guides =
        {
            "Pick the TerraForge export folder, check what it will make, then import.",
            "Pick a preset first, then change single settings if you like.",
            "Pick an object, then click or drag on the ground. Shift + drag removes. Esc stops the brush.",
            "Pick a plant, then drag on the ground. Shift + drag thins plants out. Esc stops the brush.",
            "Pick a layer, then drag on the ground. Shift + drag takes it away. Esc stops the brush.",
            "Settings are kept for every Unity project on this computer.",
            "In TerraForge, use Prepare models > Send to Unity. The prefabs are made here by themselves.",
        };

        Tab tab;
        Vector2 scroll;
        bool moreSettings;
        bool showNotices;
        DefaultAsset folderAsset;
        string folderOutside = "";
        ImportPlan importPlan;
        SavePlan savePlan;
        DefaultAsset timelineFolderAsset;
        string timelineFolderOutside = "";
        TimelinePlan timelinePlan;
        string materialsFile = "";
        string materialsProblem;
        List<MaterialImporter.ExportMaterial> materialMatches;
        string status = "Ready.";

        public static bool ReduceMotion
        {
            get => EditorPrefs.GetBool("TerraForge.ReduceMotion", false);
            set => EditorPrefs.SetBool("TerraForge.ReduceMotion", value);
        }

        [MenuItem("Window/TerraForge")]
        public static void Open()
        {
            var w = GetWindow<TerraForgeWindow>();
            w.titleContent = new GUIContent("TerraForge", "TerraForge companion: edit your TerraForge scene in Unity.");
            w.minSize = new Vector2(360, 420);
        }

        void OnEnable() => tab = (Tab)EditorPrefs.GetInt("TerraForge.Tab", 0);

        void OnDisable()
        {
            Brushes.Settings.active = BrushKind.None;
            Brushes.Settings.Save();
        }

        void OnSelectionChange() => Repaint();
        void OnHierarchyChange() => Repaint();

        TerraForgeScene CurrentScene()
        {
            var all = FindObjectsByType<TerraForgeScene>(FindObjectsSortMode.None);
            if (all.Length == 0) return null;
            var selected = Selection.activeGameObject != null ? Selection.activeGameObject.GetComponentInParent<TerraForgeScene>() : null;
            return selected != null ? selected : all[0];
        }

        void OnGUI()
        {
            HandleEscape();

            // Fixed top row of tabs.
            var newTab = (Tab)GUILayout.Toolbar((int)tab, TabLabels, GUILayout.Height(26));
            if (newTab != tab)
            {
                tab = newTab;
                EditorPrefs.SetInt("TerraForge.Tab", (int)tab);
                Brushes.Settings.active = BrushKind.None;
                SceneView.RepaintAll();
            }

            // Guide: one line, always in the same place.
            EditorGUILayout.LabelField(Guides[(int)tab], EditorStyles.wordWrappedMiniLabel);
            EditorGUILayout.Space(4);

            TerraForgeScene scene = CurrentScene();
            Brushes.Scene = scene;

            scroll = EditorGUILayout.BeginScrollView(scroll);
            switch (tab)
            {
                case Tab.Scene: SceneTab(scene); break;
                case Tab.SkyAndWeather: WeatherTab(); break;
                case Tab.Objects: ObjectsTab(scene); break;
                case Tab.Plants: PlantsTab(scene); break;
                case Tab.GroundPaint: GroundTab(scene); break;
                case Tab.Settings: SettingsTab(); break;
                case Tab.Library: LibraryTab(); break;
            }
            EditorGUILayout.EndScrollView();

            // Status line: keeps the last thing that happened until something new happens.
            if (!string.IsNullOrEmpty(Brushes.LastAction))
            {
                status = Brushes.LastAction;
                Brushes.LastAction = "";
            }
            EditorGUILayout.Space(2);
            using (new EditorGUILayout.HorizontalScope(EditorStyles.helpBox))
            {
                GUILayout.Label(status, EditorStyles.wordWrappedLabel);
                GUILayout.FlexibleSpace();
                showNotices = GUILayout.Toggle(showNotices, new GUIContent($"Notices: {TerraForgeNotices.Items.Count}", "Messages that need no action right now. Nothing pops up over your work."), EditorStyles.miniButton, GUILayout.Width(80));
            }
            if (showNotices)
            {
                foreach (var n in TerraForgeNotices.Items)
                    EditorGUILayout.LabelField("• " + n, EditorStyles.wordWrappedMiniLabel);
                if (TerraForgeNotices.Items.Count > 0 && GUILayout.Button(new GUIContent("Clear notices", "Empties the Notices list.")))
                    TerraForgeNotices.Items.Clear();
            }
        }

        void HandleEscape()
        {
            Event e = Event.current;
            if (e.type == EventType.KeyDown && e.keyCode == KeyCode.Escape && Brushes.Settings.active != BrushKind.None)
            {
                Brushes.Settings.active = BrushKind.None;
                status = "Brush stopped.";
                SceneView.RepaintAll();
                e.Use();
            }
        }

        // ---------- Scene ----------

        void SceneTab(TerraForgeScene scene)
        {
            Header("Bring a TerraForge export into Unity");
            EditorGUI.BeginChangeCheck();
            folderAsset = (DefaultAsset)EditorGUILayout.ObjectField(
                new GUIContent("Export folder", "The folder TerraForge exported (it holds scene.json). Drag it here from the Project window."),
                folderAsset, typeof(DefaultAsset), false);
            if (EditorGUI.EndChangeCheck())
            {
                folderOutside = "";
                importPlan = null;
            }
            using (new EditorGUILayout.HorizontalScope())
            {
                GUILayout.Label(string.IsNullOrEmpty(folderOutside) ? "" : folderOutside, EditorStyles.miniLabel);
                if (GUILayout.Button(new GUIContent("Choose a folder outside the project…", "Pick an export folder that is not inside this Unity project. Imported glTF meshes only work for folders inside Assets."), GUILayout.Width(230)))
                {
                    string picked = EditorUtility.OpenFolderPanel("TerraForge export folder", folderOutside, "");
                    if (!string.IsNullOrEmpty(picked))
                    {
                        folderOutside = picked;
                        folderAsset = null;
                        importPlan = null;
                    }
                }
            }

            string folder = folderAsset != null ? AssetDatabase.GetAssetPath(folderAsset) : folderOutside;
            if (!string.IsNullOrEmpty(folder))
            {
                if (GUILayout.Button(new GUIContent("Check what this export will make", "Reads the export and lists what the import will add. Changes nothing.")))
                    importPlan = SceneImporter.Plan(folder);
                if (importPlan != null)
                {
                    using (new EditorGUILayout.VerticalScope(EditorStyles.helpBox))
                    {
                        foreach (var line in importPlan.willMake)
                            EditorGUILayout.LabelField("• " + line, EditorStyles.wordWrappedLabel);
                        foreach (var p in importPlan.problems)
                            Warning("Problem: " + p);
                        if (importPlan.replaces != null)
                            EditorGUILayout.LabelField("This replaces the TerraForge scene already in this Unity scene. Unsaved Unity changes to it are lost (save back first).", EditorStyles.wordWrappedLabel);
                        EditorGUILayout.LabelField("You can undo this with Ctrl+Z.", EditorStyles.wordWrappedMiniLabel);
                    }
                    using (new EditorGUI.DisabledScope(!importPlan.CanImport))
                    {
                        string label = importPlan.replaces != null ? "Replace with this export" : "Import into this scene";
                        if (GUILayout.Button(new GUIContent(label, "Makes the ground, objects, plants and weather in the open Unity scene."), GUILayout.Height(28)))
                        {
                            var made = SceneImporter.Import(importPlan);
                            status = $"Imported {made.sceneName}. You can undo this.";
                            importPlan = null;
                        }
                    }
                }
            }

            EditorGUILayout.Space(12);
            TimelineSection();

            EditorGUILayout.Space(12);
            Header("Save your Unity changes back to TerraForge");
            if (scene == null)
            {
                EditorGUILayout.LabelField("No TerraForge scene in this Unity scene yet. Import one first.", EditorStyles.wordWrappedLabel);
                return;
            }
            EditorGUILayout.LabelField($"Scene: {scene.sceneName}", EditorStyles.wordWrappedLabel);
            EditorGUILayout.LabelField($"Export folder: {scene.bundleFolder}", EditorStyles.wordWrappedMiniLabel);
            if (GUILayout.Button(new GUIContent("Check what will be saved", "Compares Unity with the export folder and lists the changes. Changes nothing.")))
                savePlan = SaveBack.Plan(scene);
            if (savePlan != null && savePlan.root == scene)
            {
                using (new EditorGUILayout.VerticalScope(EditorStyles.helpBox))
                {
                    foreach (var p in savePlan.problems)
                        Warning("Problem: " + p);
                    if (savePlan.problems.Count == 0)
                    {
                        foreach (var line in savePlan.Lines())
                            EditorGUILayout.LabelField("• " + line, EditorStyles.wordWrappedLabel);
                        EditorGUILayout.LabelField("The old files stay next to the new ones as copies ending in .before-unity. TerraForge reads the new files the next time it opens this export.", EditorStyles.wordWrappedMiniLabel);
                    }
                }
                using (new EditorGUI.DisabledScope(savePlan.problems.Count > 0 || !savePlan.AnyChange))
                {
                    if (GUILayout.Button(new GUIContent("Save these changes to TerraForge", "Writes the changes above into the export folder."), GUILayout.Height(28)))
                    {
                        SaveBack.Save(savePlan);
                        status = "Saved your changes to the TerraForge export folder.";
                        savePlan = null;
                    }
                }
            }
        }

        void TimelineSection()
        {
            Header("Bring a TerraForge timeline into Unity");
            EditorGUI.BeginChangeCheck();
            timelineFolderAsset = (DefaultAsset)EditorGUILayout.ObjectField(
                new GUIContent("Timeline folder", "The folder TerraForge's Export timeline for Unity made (it holds timeline.json). Import the scene above first, so moving objects find their object."),
                timelineFolderAsset, typeof(DefaultAsset), false);
            if (EditorGUI.EndChangeCheck())
            {
                timelineFolderOutside = "";
                timelinePlan = null;
            }
            using (new EditorGUILayout.HorizontalScope())
            {
                GUILayout.Label(timelineFolderOutside, EditorStyles.miniLabel);
                if (GUILayout.Button(new GUIContent("Choose a folder outside the project…", "Pick a timeline folder that is not inside this Unity project. Character files are copied into Assets/TerraForge/Timelines."), GUILayout.Width(230)))
                {
                    string picked = EditorUtility.OpenFolderPanel("TerraForge timeline folder", timelineFolderOutside, "");
                    if (!string.IsNullOrEmpty(picked))
                    {
                        timelineFolderOutside = picked;
                        timelineFolderAsset = null;
                        timelinePlan = null;
                    }
                }
            }
            string folder = timelineFolderAsset != null ? AssetDatabase.GetAssetPath(timelineFolderAsset) : timelineFolderOutside;
            if (string.IsNullOrEmpty(folder))
                return;
            if (GUILayout.Button(new GUIContent("Check what this timeline will make", "Reads timeline.json and lists the tracks the import will make. Changes nothing.")))
                timelinePlan = TimelineImporter.Plan(folder);
            if (timelinePlan == null)
                return;
            using (new EditorGUILayout.VerticalScope(EditorStyles.helpBox))
            {
                foreach (var line in timelinePlan.willMake)
                    EditorGUILayout.LabelField("• " + line, EditorStyles.wordWrappedLabel);
                foreach (var line in timelinePlan.skipped)
                    EditorGUILayout.LabelField("• Left out: " + line, EditorStyles.wordWrappedLabel);
                foreach (var p in timelinePlan.problems)
                    Warning("Problem: " + p);
                if (timelinePlan.replaces != null)
                    EditorGUILayout.LabelField("This replaces the timeline of the same name already in this Unity scene.", EditorStyles.wordWrappedLabel);
                EditorGUILayout.LabelField("You can undo this with Ctrl+Z. The Timeline file itself stays in Assets/TerraForge/Timelines.", EditorStyles.wordWrappedMiniLabel);
            }
            using (new EditorGUI.DisabledScope(!timelinePlan.CanImport))
            {
                if (GUILayout.Button(new GUIContent(timelinePlan.replaces != null ? "Replace with this timeline" : "Import timeline", "Makes the Unity Timeline and its cameras in the open Unity scene. Open Window > Sequencing > Timeline to play or scrub it."), GUILayout.Height(28)))
                {
                    var director = TimelineImporter.Import(timelinePlan);
                    status = $"Imported the timeline {timelinePlan.file.name}. Select it and open Window > Sequencing > Timeline to play it. You can undo this.";
                    timelinePlan = null;
                    Selection.activeGameObject = director.gameObject;
                }
            }
        }

        // ---------- Sky and weather ----------

        void WeatherTab()
        {
            if (!WeatherBridge.Installed)
            {
                EditorGUILayout.LabelField("The sky and weather part of this package is not installed yet. It comes in its own update.", EditorStyles.wordWrappedLabel);
                return;
            }
            Component weather = WeatherBridge.FindInScene();
            if (weather == null)
            {
                EditorGUILayout.LabelField("This Unity scene has no TerraForge sky and weather yet.", EditorStyles.wordWrappedLabel);
                if (GUILayout.Button(new GUIContent("Add sky and weather to this scene", "Adds the TerraForge sky, fog and weather with TerraForge's starting settings. You can undo this.")))
                {
                    var host = CurrentScene() != null ? CurrentScene().gameObject : new GameObject("TerraForge sky and weather");
                    if (host.scene.IsValid() && host.GetComponent<TerraForgeScene>() == null)
                        Undo.RegisterCreatedObjectUndo(host, "Add sky and weather");
                    WeatherBridge.AddTo(host);
                    status = "Added sky and weather. You can undo this.";
                }
                return;
            }

            // Reduce motion holds the weather still everywhere.
            if (ReduceMotion)
                WeatherBridge.SetHoldStill(weather, true);

            Header("Presets");
            string[] names = WeatherBridge.PresetNames();
            for (int i = 0; i < names.Length; i += 4)
                using (new EditorGUILayout.HorizontalScope())
                    for (int j = i; j < Mathf.Min(i + 4, names.Length); j++)
                        if (GUILayout.Button(new GUIContent(names[j], $"Sets clouds, fog, rain, snow and wind to \"{names[j]}\". Time of day and wind direction stay. You can undo this.")))
                        {
                            WeatherBridge.ApplyPreset(weather, names[j]);
                            status = $"Weather preset: {names[j]}. You can undo this.";
                        }

            var so = new SerializedObject(weather);
            so.Update();
            Header("Settings");
            Slider(so, "time_of_day", "Time of day (hours)", "Hour of the day, 0 to 24. 12 is midday.", 0f, 24f);
            Slider(so, "clouds", "Clouds", "How much of the sky is covered: 0 = clear, 1 = fully cloudy.", 0f, 1f);
            Slider(so, "fog", "Fog", "How thick the ground fog is: 0 = none, 1 = very thick.", 0f, 1f);
            Slider(so, "rain", "Rain", "How hard it rains: 0 = none, 1 = a storm.", 0f, 1f);
            Slider(so, "snow", "Snowfall", "How hard it snows: 0 = none, 1 = a blizzard.", 0f, 1f);
            Slider(so, "wind_speed", "Wind strength (m/s)", "Steady wind speed in metres per second. 5 is a breeze, 15 is strong.", 0f, 30f);

            moreSettings = EditorGUILayout.Foldout(moreSettings, new GUIContent("More settings", "Fog height, wind direction, gusts, ground wetness and the sun's path."), true);
            if (moreSettings)
            {
                EditorGUI.indentLevel++;
                Slider(so, "fog_height", "Fog height (m)", "How far the fog reaches above the fog floor, in metres.", 1f, 300f);
                Slider(so, "fog_floor", "Fog floor (m)", "World height where the fog is thickest, in metres.", -200f, 500f);
                Slider(so, "wind_from", "Wind comes from (°)", "Compass direction the wind blows from: 0 = north, 90 = east (TerraForge's compass).", 0f, 360f);
                Slider(so, "gusts", "Gusts", "How much the wind rises and falls: 0 = steady, 1 = very gusty.", 0f, 1f);
                Toggle(so, "ground_follows_weather", "Ground follows the weather", "On: rain makes the ground wet and snow covers it. Off: set wetness and snow cover yourself.");
                var follows = Prop(so, "ground_follows_weather");
                using (new EditorGUI.DisabledScope(follows != null && follows.boolValue))
                {
                    Slider(so, "wetness", "Ground wetness", "How wet surfaces look: darker and shinier. Used when the ground does not follow the weather.", 0f, 1f);
                    Slider(so, "snow_cover", "Snow on ground", "How much snow lies on the ground. Used when the ground does not follow the weather.", 0f, 1f);
                }
                Slider(so, "sunrise", "Sunrise time (hours)", "Hour the sun comes up.", 0f, 24f);
                Slider(so, "sunset", "Sunset time (hours)", "Hour the sun goes down.", 0f, 24f);
                Slider(so, "highest_sun", "Highest sun (°)", "How high the sun gets at midday, in degrees above the horizon.", 0f, 90f);
                Slider(so, "sunrise_direction", "Sunrise direction (°)", "Compass direction where the sun comes up: 90 = east.", 0f, 360f);
                EditorGUI.indentLevel--;
            }
            if (so.ApplyModifiedProperties())
            {
                WeatherBridge.Refresh(weather);
                status = "Changed the weather. You can undo this.";
            }

            EditorGUILayout.Space(6);
            using (new EditorGUI.DisabledScope(ReduceMotion))
            {
                bool moving = !WeatherBridge.HoldStill(weather);
                bool now = EditorGUILayout.Toggle(new GUIContent("Weather moves", ReduceMotion
                    ? "Held still because Reduce motion is on (Settings tab)."
                    : "On: clouds drift, rain falls and plants sway. Off: everything holds still. In the Scene view, turn on \"Always Refresh\" to see it move."), moving);
                if (now != moving)
                {
                    Undo.RecordObject(weather, now ? "Let the weather move" : "Hold the weather still");
                    WeatherBridge.SetHoldStill(weather, !now);
                }
            }
        }

        // ---------- Objects ----------

        void ObjectsTab(TerraForgeScene scene)
        {
            if (!NeedScene(scene)) return;
            var s = Brushes.Settings;
            BrushToggle(BrushKind.Objects, "Spread objects");
            if (scene.assets.Count == 0)
            {
                EditorGUILayout.LabelField("This export lists no objects to place.", EditorStyles.wordWrappedLabel);
                return;
            }
            var names = scene.assets.Select(a => new GUIContent(string.IsNullOrEmpty(a.name) ? a.id : a.name)).ToArray();
            s.assetIndex = EditorGUILayout.Popup(new GUIContent("Object", "Which object the brush places."), Mathf.Clamp(s.assetIndex, 0, names.Length - 1), names);
            s.radius = EditorGUILayout.Slider(new GUIContent("Brush size (m)", "Radius of the brush circle in metres."), s.radius, 0.5f, 100f);
            s.perHundred = EditorGUILayout.Slider(new GUIContent("Objects per 100 m²", "How many of this object a fully brushed area gets, per 100 square metres (a 10 × 10 m patch)."), s.perHundred, 0.05f, 50f);
            s.gap = EditorGUILayout.Slider(new GUIContent("Smallest gap (m)", "No two objects are placed closer than this, in metres."), s.gap, 0f, 20f);
            s.sizeMode = (SizeMode)EditorGUILayout.Popup(new GUIContent("Size", "Same size: all the usual size. Random size: any size between smallest and largest, equally likely. Mostly usual size: most near the usual size, a few bigger or smaller, never past the limits."),
                (int)s.sizeMode, new[] { new GUIContent("Same size"), new GUIContent("Random size"), new GUIContent("Mostly usual size") });
            if (s.sizeMode != SizeMode.RandomSize)
                s.usualSize = EditorGUILayout.Slider(new GUIContent("Usual size (×)", "Size as a multiple of the object's own size. 1 = as made."), s.usualSize, 0.05f, 5f);
            if (s.sizeMode != SizeMode.SameSize)
            {
                s.minSize = EditorGUILayout.Slider(new GUIContent("Smallest size (×)", "Smallest size, as a multiple of the object's own size."), s.minSize, 0.05f, 5f);
                s.maxSize = EditorGUILayout.Slider(new GUIContent("Largest size (×)", "Largest size, as a multiple of the object's own size."), s.maxSize, 0.05f, 5f);
            }
            moreSettings = EditorGUILayout.Foldout(moreSettings, new GUIContent("More settings", "Turning, leaning with the slope and what Shift removes."), true);
            if (moreSettings)
            {
                EditorGUI.indentLevel++;
                s.randomTurn = EditorGUILayout.Toggle(new GUIContent("Random turn", "Turns each new object to a random direction."), s.randomTurn);
                s.lean = EditorGUILayout.Slider(new GUIContent("Lean with slope", "0 = stands straight up, 1 = leans fully with the ground."), s.lean, 0f, 1f);
                s.eraseEveryKind = EditorGUILayout.Toggle(new GUIContent("Shift removes every kind", "Off: Shift + drag removes only the chosen object. On: it removes every object under the brush."), s.eraseEveryKind);
                EditorGUI.indentLevel--;
            }

            EditorGUILayout.Space(8);
            EditorGUILayout.LabelField($"Objects in the scene: {SaveBack.Objects(scene).Count():N0}. Move, turn or resize any of them with Unity's own tools.", EditorStyles.wordWrappedMiniLabel);
            if (GUILayout.Button(new GUIContent("Put selected objects on the ground", "Drops each selected TerraForge object onto the ground, after you have changed the ground shape. You can undo this.")))
            {
                var picked = Selection.gameObjects.Select(g => g.GetComponent<TerraForgeObject>()).Where(o => o != null).ToList();
                foreach (var o in picked)
                {
                    Undo.RecordObject(o.transform, "Put objects on the ground");
                    ObjectInfo info = o.ToInfo(scene);
                    info.ground_offset = 0f;
                    o.Apply(info, scene);
                }
                status = $"Put {picked.Count} objects on the ground. You can undo this.";
            }

            Header("Materials from TerraForge");
            foreach (var m in scene.materials.Where(m => m.material != null))
                EditorGUILayout.LabelField($"• {AssetLabel(scene, m.asset)}: {m.material.name}", EditorStyles.wordWrappedMiniLabel);
            if (GUILayout.Button(new GUIContent("Check materials in an objects export…", "Pick the objects.json that TerraForge's Export objects for Unity made. Lists which objects get which material. Changes nothing.")))
            {
                string picked = EditorUtility.OpenFilePanel("objects.json from TerraForge", "", "json");
                if (!string.IsNullOrEmpty(picked))
                {
                    materialsFile = picked;
                    materialMatches = MaterialImporter.FromObjectsExport(scene, picked, out materialsProblem);
                }
            }
            if (materialMatches != null)
            {
                using (new EditorGUILayout.VerticalScope(EditorStyles.helpBox))
                {
                    if (materialsProblem != null)
                        Warning("Problem: " + materialsProblem);
                    else if (materialMatches.Count == 0)
                        EditorGUILayout.LabelField("No object in this export has a material.", EditorStyles.wordWrappedLabel);
                    foreach (var m in materialMatches)
                    {
                        if (m.matchedAsset != null)
                            EditorGUILayout.LabelField($"• {m.material.name} on every {AssetLabel(scene, m.matchedAsset)}", EditorStyles.wordWrappedLabel);
                        else
                            EditorGUILayout.LabelField($"• {m.material.name}: left out, this scene has no \"{m.name}\"", EditorStyles.wordWrappedLabel);
                    }
                    EditorGUILayout.LabelField("You can undo this with Ctrl+Z.", EditorStyles.wordWrappedMiniLabel);
                }
                using (new EditorGUI.DisabledScope(materialMatches.All(m => m.matchedAsset == null)))
                {
                    if (GUILayout.Button(new GUIContent("Use these materials", "Makes each Unity material from TerraForge's export and puts it on the objects listed above, and on new ones you spread later."), GUILayout.Height(28)))
                    {
                        string baseFolder = Path.GetDirectoryName(materialsFile);
                        int objects = 0, used = 0;
                        foreach (var m in materialMatches.Where(m => m.matchedAsset != null))
                        {
                            Material mat = MaterialImporter.Load(baseFolder, m.material);
                            if (mat == null) continue;
                            objects += MaterialImporter.Assign(scene, m.matchedAsset, mat);
                            used++;
                        }
                        status = used > 0
                            ? $"Used {used} TerraForge materials on {objects} objects. You can undo this."
                            : "No material could be made. The Notices list says why.";
                        materialMatches = null;
                    }
                }
            }
        }

        static string AssetLabel(TerraForgeScene scene, string id)
        {
            AssetInfo a = scene.FindAsset(id);
            return a != null && !string.IsNullOrEmpty(a.name) ? a.name : id;
        }

        // ---------- Plants ----------

        void PlantsTab(TerraForgeScene scene)
        {
            if (!NeedScene(scene)) return;
            var plants = scene.GetComponent<TerraForgePlants>();
            if (plants == null || plants.kinds.Count == 0)
            {
                EditorGUILayout.LabelField("This export has no plants to paint.", EditorStyles.wordWrappedLabel);
                return;
            }
            var s = Brushes.Settings;
            BrushToggle(BrushKind.Plants, "Paint plants");
            var names = plants.kinds.Select(k => new GUIContent(PlantLabel(k.asset), k.asset)).ToArray();
            s.plantIndex = EditorGUILayout.Popup(new GUIContent("Plant", "Which plant the brush paints."), Mathf.Clamp(s.plantIndex, 0, names.Length - 1), names);
            s.radius = EditorGUILayout.Slider(new GUIContent("Brush size (m)", "Radius of the brush circle in metres."), s.radius, 0.5f, 100f);
            s.strength = EditorGUILayout.Slider(new GUIContent("Strength", "How fast the brush adds or thins plants: 0.1 = gently, 1 = at once."), s.strength, 0.05f, 1f);
            s.fillTo = EditorGUILayout.Slider(new GUIContent("Fill up to (%)", "The brush stops adding when the ground is this covered. 100% = as many as the plant allows."), s.fillTo * 100f, 5f, 100f) / 100f;
            moreSettings = EditorGUILayout.Foldout(moreSettings, new GUIContent("More settings", "How thick a plant grows, its size range, how it bends in the wind and how far away it shows."), true);
            if (moreSettings)
            {
                EditorGUI.indentLevel++;
                var kind = plants.kinds[Mathf.Clamp(s.plantIndex, 0, plants.kinds.Count - 1)];
                EditorGUI.BeginChangeCheck();
                float perSlot = EditorGUILayout.Slider(new GUIContent("Plants per slot", $"Plants in a fully covered slot. This plant uses {kind.slot:0.##} × {kind.slot:0.##} m slots."), kind.perSlot, 0.1f, 10f);
                float minS = EditorGUILayout.Slider(new GUIContent("Smallest size (×)", "Smallest plant, as a multiple of its own size."), kind.minScale, 0.05f, 5f);
                float maxS = EditorGUILayout.Slider(new GUIContent("Largest size (×)", "Largest plant, as a multiple of its own size."), kind.maxScale, 0.05f, 5f);
                float stiff = EditorGUILayout.Slider(new GUIContent("Wind it bends at (m/s)", "Wind speed at which the top leans half of its furthest. Higher = stiffer."), kind.stiffness, 0.5f, 60f);
                float fade = EditorGUILayout.Slider(new GUIContent("Fade distance (m)", "The plant shrinks away near this distance from the camera, as in TerraForge. 0 = never."), kind.fadeDistance, 0f, 2000f);
                float far = EditorGUILayout.Slider(new GUIContent("Draw distance (m)", "Unity only: plants farther than this are not drawn. 0 = all, like TerraForge."), plants.drawDistance, 0f, 5000f);
                if (EditorGUI.EndChangeCheck())
                {
                    Undo.RecordObject(plants, "Change plant settings");
                    kind.perSlot = perSlot; kind.minScale = minS; kind.maxScale = maxS; kind.stiffness = stiff; kind.fadeDistance = fade;
                    plants.drawDistance = far;
                    plants.MarkChanged();
                    status = "Changed plant settings. You can undo this.";
                }
                EditorGUI.indentLevel--;
            }
            EditorGUILayout.Space(8);
            EditorGUILayout.LabelField($"Plants drawn: about {plants.PlantCount:N0}.", EditorStyles.wordWrappedMiniLabel);
        }

        static string PlantLabel(string id)
        {
            if (string.IsNullOrEmpty(id)) return "(no name)";
            string t = id.Replace('_', ' ');
            return char.ToUpperInvariant(t[0]) + t.Substring(1);
        }

        // ---------- Ground paint ----------

        void GroundTab(TerraForgeScene scene)
        {
            if (!NeedScene(scene)) return;
            if (scene.layers.Count == 0)
            {
                EditorGUILayout.LabelField("This ground has no paint layers. To change the ground's shape, select the Ground object and use Unity's terrain tools; Save back includes the new shape.", EditorStyles.wordWrappedLabel);
                return;
            }
            var s = Brushes.Settings;
            BrushToggle(BrushKind.GroundPaint, "Paint the ground");
            var names = scene.layers.Select(l => new GUIContent(l.name)).ToArray();
            s.layerIndex = EditorGUILayout.Popup(new GUIContent("Layer", "Which ground layer the brush paints."), Mathf.Clamp(s.layerIndex, 0, names.Length - 1), names);
            s.radius = EditorGUILayout.Slider(new GUIContent("Brush size (m)", "Radius of the brush circle in metres."), s.radius, 0.5f, 100f);
            s.strength = EditorGUILayout.Slider(new GUIContent("Strength", "How fast the layer builds up: 0.1 = gently, 1 = at once."), s.strength, 0.05f, 1f);
            moreSettings = EditorGUILayout.Foldout(moreSettings, new GUIContent("More settings", "Layer colours."), true);
            if (moreSettings)
            {
                EditorGUI.indentLevel++;
                foreach (var layer in scene.layers)
                {
                    EditorGUI.BeginChangeCheck();
                    Color c = EditorGUILayout.ColorField(new GUIContent(layer.name + " colour", "The colour this layer gives the ground."), layer.color.gamma, true, false, false).linear;
                    if (EditorGUI.EndChangeCheck())
                    {
                        Undo.RecordObject(scene, "Change layer colour");
                        layer.color = c;
                        scene.RefreshGroundColor();
                        status = $"Changed the {layer.name} colour. You can undo this.";
                    }
                }
                EditorGUI.indentLevel--;
            }
            EditorGUILayout.Space(8);
            EditorGUILayout.LabelField("To change the ground's shape (raise, lower, smooth), select the Ground object and use Unity's own terrain tools. Save back includes the new shape.", EditorStyles.wordWrappedMiniLabel);
        }

        // ---------- Settings ----------

        void SettingsTab()
        {
            Header("Comfort");
            bool rm = EditorGUILayout.Toggle(new GUIContent("Reduce motion", "Holds clouds, rain, snow and plant sway still in the Scene view."), ReduceMotion);
            if (rm != ReduceMotion)
            {
                ReduceMotion = rm;
                status = rm ? "Reduce motion is on: weather holds still." : "Reduce motion is off.";
                Component weather = WeatherBridge.FindInScene();
                if (weather != null && rm)
                    WeatherBridge.SetHoldStill(weather, true);
            }
        }

        // ---------- Library ----------

        LibraryPlan libraryPlan;

        void LibraryTab()
        {
            if (!string.IsNullOrEmpty(LibraryImporter.LastResult))
            {
                status = LibraryImporter.LastResult;
                LibraryImporter.LastResult = "";
                libraryPlan = null;
            }
            libraryPlan ??= LibraryImporter.Plan();
            Header("Models from TerraForge");
            EditorGUILayout.LabelField($"Folder: {LibraryImporter.Folder}", EditorStyles.wordWrappedMiniLabel);
            if (libraryPlan.manifest != null)
            {
                EditorGUILayout.LabelField($"{libraryPlan.manifest.assets.Length} models. Each gets a prefab with a LOD Group beside its .glb files.", EditorStyles.wordWrappedLabel);
                foreach (var line in libraryPlan.willMake)
                    EditorGUILayout.LabelField("• " + line, EditorStyles.wordWrappedMiniLabel);
            }
            foreach (var p in libraryPlan.problems)
                Warning(p);

            EditorGUILayout.Space(6);
            bool auto = EditorGUILayout.Toggle(new GUIContent("Make prefabs by themselves",
                "On: each time TerraForge sends models, their prefabs are made or updated here straight away. Off: press the button below."), LibraryImporter.BuildByItself);
            if (auto != LibraryImporter.BuildByItself)
            {
                LibraryImporter.BuildByItself = auto;
                status = auto ? "Prefabs are made by themselves when models arrive." : "Prefabs are made only when you press the button.";
            }
            using (new EditorGUILayout.HorizontalScope())
            {
                GUI.enabled = libraryPlan.CanBuild;
                if (GUILayout.Button(new GUIContent("Make prefabs now", "Makes or updates one prefab per model listed above. Only files in the Library folder change.")))
                {
                    int n = LibraryImporter.Build(libraryPlan);
                    status = LibraryImporter.LastResult;
                    LibraryImporter.LastResult = "";
                    libraryPlan = null;
                    if (n > 0)
                        EditorGUIUtility.PingObject(AssetDatabase.LoadAssetAtPath<UnityEngine.Object>(LibraryImporter.Folder));
                }
                GUI.enabled = true;
                if (GUILayout.Button(new GUIContent("Check again", "Reads the list TerraForge sent again.")))
                    libraryPlan = null;
            }
            EditorGUILayout.Space(4);
            EditorGUILayout.LabelField("Tip: tags from TerraForge become asset labels, so typing l:pirate in the Project window finds those models.", EditorStyles.wordWrappedMiniLabel);
        }

        // ---------- small helpers ----------

        void BrushToggle(BrushKind kind, string label)
        {
            bool on = Brushes.Settings.active == kind;
            bool now = GUILayout.Toggle(on, new GUIContent(on ? label + ": on (Esc stops)" : label + ": off",
                "Turns the brush on or off. While it is on, clicks in the Scene view paint instead of selecting."), "Button", GUILayout.Height(26));
            if (now != on)
            {
                Brushes.Settings.active = now ? kind : BrushKind.None;
                status = now ? $"{label}: brush on." : "Brush stopped.";
                SceneView.RepaintAll();
            }
            EditorGUILayout.Space(4);
        }

        bool NeedScene(TerraForgeScene scene)
        {
            if (scene != null) return true;
            EditorGUILayout.LabelField("No TerraForge scene in this Unity scene yet. Import one in the Scene tab.", EditorStyles.wordWrappedLabel);
            return false;
        }

        static void Header(string text)
        {
            EditorGUILayout.Space(4);
            EditorGUILayout.LabelField(text, EditorStyles.boldLabel);
        }

        static void Warning(string text)
        {
            var style = new GUIStyle(EditorStyles.wordWrappedLabel) { normal = { textColor = new Color(0.878f, 0.478f, 0.478f) } };
            EditorGUILayout.LabelField(text, style);
        }

        static SerializedProperty Prop(SerializedObject so, string field) => so.FindProperty("settings." + field);

        static void Slider(SerializedObject so, string field, string label, string tip, float min, float max)
        {
            var p = Prop(so, field);
            if (p == null) return;
            EditorGUILayout.Slider(p, min, max, new GUIContent(label, tip));
        }

        static void Toggle(SerializedObject so, string field, string label, string tip)
        {
            var p = Prop(so, field);
            if (p == null) return;
            EditorGUILayout.PropertyField(p, new GUIContent(label, tip));
        }
    }
}
