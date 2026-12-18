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
    /// Window > TerraForge (also TerraForge > Open TerraForge window). One window with a fixed
    /// layout: a list of pages down the left side (they never move), and on the right the page's
    /// title, a one-line guide, its step-by-step tutorial (folded away once you know it), the
    /// page's buttons and settings, and a status line at the bottom that keeps the last thing
    /// that happened. The tutorials come from Documentation~/Tutorials.md in this package, so the
    /// window and the written guide always say the same thing.
    /// </summary>
    public partial class TerraForgeWindow : EditorWindow
    {
        // The page list, the frame around the pages and the help tools are in TerraForgeWindowShell.cs;
        // the pages rebuilt in UI Toolkit are in TerraForgeWindowNative.cs.

        // ---------- Scene ----------

        void SceneTab(TerraForgeScene scene)
        {
            using (new EditorGUILayout.HorizontalScope(EditorStyles.helpBox))
            {
                EditorGUILayout.LabelField("No TerraForge export yet? Practise with the sample scene that comes with this package.", EditorStyles.wordWrappedLabel);
                if (GUILayout.Button(new GUIContent("Import the sample scene", "Copies the sample into Assets/Samples/TerraForge Companion and imports it into the open Unity scene. Edit > Undo takes the import back."), GUILayout.Width(170), GUILayout.Height(24)))
                    status = ImportSampleScene();
            }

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

        static string AssetLabel(TerraForgeScene scene, string id)
        {
            AssetInfo a = scene.FindAsset(id);
            return a != null && !string.IsNullOrEmpty(a.name) ? a.name : id;
        }

        // ---------- Plants ----------

        static string PlantLabel(string id)
        {
            if (string.IsNullOrEmpty(id)) return "(no name)";
            string t = id.Replace('_', ' ');
            return char.ToUpperInvariant(t[0]) + t.Substring(1);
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
