using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using UnityEditor;
using UnityEngine;
using UnityEngine.Rendering;
using UnityEngine.UIElements;

namespace TerraForge.EditorTools
{
    /// <summary>
    /// The pages about bringing things in from TerraForge and saving back, in the new look:
    /// Import and save (scene, timeline, save back), Library models, Lakes and rivers, and Pictures.
    /// </summary>
    public partial class TerraForgeWindow
    {
        // ---------- shared pieces ----------

        /// <summary>A panel listing what a check found: the things it will make, then any problems.</summary>
        static VisualElement PlanBox(IEnumerable<string> lines, IEnumerable<string> problems, params string[] notes)
        {
            var box = new VisualElement();
            TfUi.Pad(box, 8, 10);
            TfUi.Round(box, 6);
            box.style.backgroundColor = TfUi.Pal.raised;
            box.style.marginTop = 6f;
            foreach (var line in lines) box.Add(TfUi.Text("• " + line, TfUi.BodySize, TfUi.Pal.text));
            foreach (var p in problems) box.Add(TfUi.Notice(p, TfNotice.Problem));
            foreach (var n in notes.Where(n => !string.IsNullOrEmpty(n))) { box.Add(TfUi.Space(2)); box.Add(TfUi.Hint(n)); }
            return box;
        }

        /// <summary>A folder picker: a folder in the project, or one outside it chosen from disk.</summary>
        VisualElement FolderPicker(string label, string tip, DefaultAsset inside, string outside, string panelTitle, Action<DefaultAsset> setInside, Action<string> setOutside)
        {
            var box = new VisualElement();
            box.Add(TfUi.Object<DefaultAsset>(label, tip, inside, a => { setInside(a); RebuildPage(); }));
            var row = TfUi.Row(6);
            row.style.alignItems = Align.Center;
            row.style.marginTop = 2f;
            var shown = TfUi.Hint(string.IsNullOrEmpty(outside) ? "Or pick a folder that is not inside this Unity project." : "Outside the project: " + outside);
            shown.style.flexGrow = 1;
            shown.style.flexShrink = 1;
            TfUi.Add(row, shown, TfUi.Button("Choose a folder", "Pick a folder from anywhere on this computer.", () =>
            {
                string picked = EditorUtility.OpenFolderPanel(panelTitle, outside, "");
                if (string.IsNullOrEmpty(picked)) return;
                setOutside(picked);
                RebuildPage();
            }, TfButtonStyle.Quiet, TfIcon.Files));
            box.Add(row);
            return box;
        }

        static Button Wide(Button b)
        {
            b.style.alignSelf = Align.FlexStart;
            b.style.marginTop = 6f;
            return b;
        }

        // ---------- Import and save ----------

        string SceneSignature()
        {
            var scene = CurrentScene();
            return string.Join("|", scene != null ? scene.GetHashCode() : 0, folderAsset != null, folderOutside, importPlan != null, savePlan != null, timelineFolderAsset != null, timelineFolderOutside, timelinePlan != null);
        }

        VisualElement ScenePageNative()
        {
            var page = new VisualElement();
            var scene = CurrentScene();
            if (scene == null)
            {
                page.Add(TfUi.Notice("No TerraForge export yet? Practise with the sample scene that comes with this package.", TfNotice.Info,
                    TfUi.Button("Import the sample scene", "Copies the sample into Assets/Samples/TerraForge Companion and imports it into the open Unity scene. Edit > Undo takes the import back.", () =>
                    {
                        status = ImportSampleScene();
                        RebuildPage();
                    }, TfButtonStyle.Primary, TfIcon.Import)));
                page.Add(TfUi.Space(6));
            }
            page.Add(SceneImportSection(scene == null));
            page.Add(TimelineImportSection());
            page.Add(SaveBackSection(scene));
            return page;
        }

        VisualElement SceneImportSection(bool open)
        {
            string folder = folderAsset != null ? AssetDatabase.GetAssetPath(folderAsset) : folderOutside;
            var section = new TfSection("scene", "import", TfKind.Files, "Bring a TerraForge scene into Unity", () => string.IsNullOrEmpty(folder) ? "Pick the export folder" : Path.GetFileName(folder), open);
            var body = section.Body;
            body.Add(TfUi.Hint("1. In TerraForge, use File > Export for Unity. 2. Pick the folder it made (it holds scene.json). 3. Check what it will make. 4. Import it."));
            body.Add(TfUi.Space(4));
            body.Add(FolderPicker("Export folder", "The folder TerraForge exported (it holds scene.json). Drag it here from the Project window. Imported glTF meshes only work for folders inside Assets.",
                folderAsset, folderOutside, "TerraForge export folder",
                a => { folderAsset = a; folderOutside = ""; importPlan = null; },
                s => { folderOutside = s; folderAsset = null; importPlan = null; }));
            if (string.IsNullOrEmpty(folder)) return section;
            body.Add(Wide(TfUi.Button("Check what this export will make", "Reads the export and lists what the import will add. Changes nothing.", () =>
            {
                importPlan = SceneImporter.Plan(folder);
                RebuildPage();
            }, importPlan == null ? TfButtonStyle.Primary : TfButtonStyle.Normal, TfIcon.Search)));
            if (importPlan == null) return section;
            body.Add(PlanBox(importPlan.willMake, importPlan.problems,
                importPlan.replaces != null ? "This replaces the TerraForge scene already in this Unity scene. Unsaved Unity changes to it are lost, so save back first." : null,
                "You can undo this with Ctrl+Z."));
            var go = Wide(TfUi.Button(importPlan.replaces != null ? "Replace with this export" : "Import into this scene", "Makes the ground, objects, plants and weather in the open Unity scene.", () =>
            {
                if (!GroundOverlap.ConfirmImport(importPlan, out string stopped))
                {
                    status = stopped;
                    return;
                }
                var made = SceneImporter.Import(importPlan);
                status = $"Imported {made.sceneName}. You can undo this.";
                importPlan = null;
                RebuildPage();
            }, TfButtonStyle.Primary, TfIcon.Import));
            go.SetEnabled(importPlan.CanImport);
            body.Add(go);
            return section;
        }

        VisualElement TimelineImportSection()
        {
            string folder = timelineFolderAsset != null ? AssetDatabase.GetAssetPath(timelineFolderAsset) : timelineFolderOutside;
            var section = new TfSection("scene", "timeline", TfKind.Play, "Bring a TerraForge timeline into Unity", () => string.IsNullOrEmpty(folder) ? "Pick the timeline folder" : Path.GetFileName(folder));
            var body = section.Body;
            body.Add(TfUi.Hint("Import the scene first, so moving objects find their object. Then pick the folder TerraForge's Export timeline for Unity made (it holds timeline.json). To make a timeline in Unity instead, use the Animate page."));
            body.Add(TfUi.Space(4));
            body.Add(FolderPicker("Timeline folder", "The folder that holds timeline.json. Character files are copied into Assets/TerraForge/Timelines.",
                timelineFolderAsset, timelineFolderOutside, "TerraForge timeline folder",
                a => { timelineFolderAsset = a; timelineFolderOutside = ""; timelinePlan = null; },
                s => { timelineFolderOutside = s; timelineFolderAsset = null; timelinePlan = null; }));
            if (string.IsNullOrEmpty(folder)) return section;
            body.Add(Wide(TfUi.Button("Check what this timeline will make", "Reads timeline.json and lists the tracks the import will make. Changes nothing.", () =>
            {
                timelinePlan = TimelineImporter.Plan(folder);
                RebuildPage();
            }, timelinePlan == null ? TfButtonStyle.Primary : TfButtonStyle.Normal, TfIcon.Search)));
            if (timelinePlan == null) return section;
            body.Add(PlanBox(timelinePlan.willMake.Concat(timelinePlan.skipped.Select(s => "Left out: " + s)), timelinePlan.problems,
                timelinePlan.replaces != null ? "This replaces the timeline of the same name already in this Unity scene." : null,
                "You can undo this with Ctrl+Z. The Timeline file itself stays in Assets/TerraForge/Timelines."));
            var go = Wide(TfUi.Button(timelinePlan.replaces != null ? "Replace with this timeline" : "Import the timeline", "Makes the Unity Timeline and its cameras in the open Unity scene.", () =>
            {
                var director = TimelineImporter.Import(timelinePlan);
                status = $"Imported the timeline {timelinePlan.file.name}. The Animate page plays and changes it. You can undo this.";
                timelinePlan = null;
                Selection.activeGameObject = director.gameObject;
                animDirector = director;
                RebuildPage();
            }, TfButtonStyle.Primary, TfIcon.Play));
            go.SetEnabled(timelinePlan.CanImport);
            body.Add(go);
            return section;
        }

        VisualElement SaveBackSection(TerraForgeScene scene)
        {
            var section = new TfSection("scene", "save", TfKind.Files, "Save your Unity changes back to TerraForge", () => scene == null ? "Import a scene first" : scene.sceneName);
            var body = section.Body;
            if (scene == null)
            {
                body.Add(TfUi.Hint("No TerraForge scene in this Unity scene yet. Import one first."));
                return section;
            }
            body.Add(TfUi.Text(scene.sceneName, TfUi.BodySize, TfUi.Pal.text, bold: true));
            body.Add(TfUi.Hint("Export folder: " + scene.bundleFolder));
            body.Add(Wide(TfUi.Button("Check what will be saved", "Compares Unity with the export folder and lists the changes. Changes nothing.", () =>
            {
                savePlan = SaveBack.Plan(scene);
                RebuildPage();
            }, savePlan == null ? TfButtonStyle.Primary : TfButtonStyle.Normal, TfIcon.Search)));
            if (savePlan == null || savePlan.root != scene) return section;
            bool ok = savePlan.problems.Count == 0;
            body.Add(PlanBox(ok ? savePlan.Lines() : Enumerable.Empty<string>(), savePlan.problems,
                ok && savePlan.AnyChange ? "The old files stay next to the new ones as copies ending in .before-unity. TerraForge reads the new files the next time it opens this export." : null,
                ok && !savePlan.AnyChange ? "Nothing has changed since the export." : null));
            var save = Wide(TfUi.Button("Save these changes to TerraForge", "Writes the changes above into the export folder.", () =>
            {
                SaveBack.Save(savePlan);
                status = "Saved your changes to the TerraForge export folder.";
                savePlan = null;
                RebuildPage();
            }, TfButtonStyle.Primary, TfIcon.Tick));
            save.SetEnabled(ok && savePlan.AnyChange);
            body.Add(save);
            return section;
        }

        // ---------- Library models ----------

        LibraryPlan libraryPlan;

        string LibrarySignature() => string.Join("|", LibraryImporter.LastResult, LibraryImporter.BuildByItself, libraryPlan == null);

        VisualElement LibraryPageNative()
        {
            if (!string.IsNullOrEmpty(LibraryImporter.LastResult))
            {
                status = LibraryImporter.LastResult;
                LibraryImporter.LastResult = "";
                libraryPlan = null;
            }
            libraryPlan ??= LibraryImporter.Plan();
            var p = TfUi.Pal;
            var card = TfUi.Card();
            card.Add(TfUi.Text("Models from TerraForge", TfUi.HeadingSize, p.text, bold: true));
            card.Add(TfUi.Hint("TerraForge's Library sends models here. Each one gets a prefab with a LOD Group beside its .glb files. Folder: " + LibraryImporter.Folder));
            if (libraryPlan.manifest != null)
            {
                card.Add(TfUi.Space(4));
                card.Add(TfUi.Text($"{libraryPlan.manifest.assets.Length} models.", TfUi.BodySize, p.text));
            }
            if (libraryPlan.willMake.Count > 0 || libraryPlan.problems.Count > 0)
                card.Add(PlanBox(libraryPlan.willMake, libraryPlan.problems));
            card.Add(TfUi.Space(6));
            card.Add(TfUi.Toggle("Make prefabs by themselves", "On: each time TerraForge sends models, their prefabs are made or updated straight away. Off: press Make prefabs now.", LibraryImporter.BuildByItself, v =>
            {
                LibraryImporter.BuildByItself = v;
                status = v ? "Prefabs are made by themselves when models arrive." : "Prefabs are made only when you press the button.";
            }));
            var row = TfUi.Row(6);
            var make = TfUi.Button("Make prefabs now", "Makes or updates one prefab per model listed above. Only files in the Library folder change.", () =>
            {
                int n = LibraryImporter.Build(libraryPlan);
                status = LibraryImporter.LastResult;
                LibraryImporter.LastResult = "";
                libraryPlan = null;
                if (n > 0) EditorGUIUtility.PingObject(AssetDatabase.LoadAssetAtPath<UnityEngine.Object>(LibraryImporter.Folder));
                RebuildPage();
            }, TfButtonStyle.Primary, TfIcon.Books);
            make.SetEnabled(libraryPlan.CanBuild);
            TfUi.Add(row, make, TfUi.Button("Check again", "Reads the list TerraForge sent again.", () => { libraryPlan = null; RebuildPage(); }, TfButtonStyle.Quiet, TfIcon.Search));
            card.Add(TfUi.Space(6));
            card.Add(row);
            card.Add(TfUi.Space(6));
            card.Add(TfUi.Hint("Tags from TerraForge become asset labels, so typing l:pirate in the Project window finds those models."));
            return card;
        }

        // ---------- Lakes and rivers ----------

        string WaterSignature()
        {
            var waters = TerraForgeFind.All<TerraForgeWater>();
            string depth = GraphicsSettings.currentRenderPipeline != null ? TerraForgeWater.DepthProblem() : "no urp";
            return string.Join("|", waters.Length, waters.Sum(w => w.GetComponentsInChildren<TerraForgeWaterBody>(true).Length), depth, waterFile != null);
        }

        VisualElement WaterPageNative()
        {
            var page = new VisualElement();
            string depth = GraphicsSettings.currentRenderPipeline != null ? TerraForgeWater.DepthProblem() : "the project does not use URP.";
            if (depth != null)
            {
                page.Add(TfUi.Notice("The water can't see the ground under it yet: " + depth + " It will look flat.", TfNotice.Warning,
                    TfUi.Button("Set up URP for water", "Turns on Depth Texture and Opaque Texture in the URP settings. Edit > Undo takes it back.", () => { RunSetup(); RebuildPage(); }, TfButtonStyle.Primary, TfIcon.Gear)));
                page.Add(TfUi.Space(6));
            }

            var waters = TerraForgeFind.All<TerraForgeWater>();
            var add = new TfSection("water", "add", TfKind.World, waters.Length == 0 ? "Add water to this scene" : "Add more water", () => waterFile != null ? waterFile.name : "Pick a water.json", waters.Length == 0);
            add.Body.Add(TfUi.Hint("A TerraForge scene import adds its water by itself. To add water on its own, use File > Export water for Unity in TerraForge, copy water.json into Assets and pick it here. It goes in with the TerraForge scene, when there is one."));
            add.Body.Add(TfUi.Object<TextAsset>("water.json", "The water.json from TerraForge's File > Export water for Unity.", waterFile, f => { waterFile = f; RebuildPage(); }));
            var build = Wide(TfUi.Button("Add this water to the scene", "Makes a TerraForge Water object with one child for each lake and river. Edit > Undo takes it back.", () =>
            {
                var go = new GameObject("TerraForge Water");
                // Water made for a TerraForge scene belongs with its ground, objects and plants.
                var owner = CurrentScene();
                if (owner != null) go.transform.SetParent(owner.transform, false);
                Undo.RegisterCreatedObjectUndo(go, "Add TerraForge water");
                var water = go.AddComponent<TerraForgeWater>();
                water.waterJson = waterFile;
                water.Build();
                Selection.activeGameObject = go;
                status = $"Added {go.GetComponentsInChildren<TerraForgeWaterBody>().Length} lakes and rivers from {waterFile.name}.";
                RebuildPage();
            }, TfButtonStyle.Primary, TfIcon.World));
            build.SetEnabled(waterFile != null);
            add.Body.Add(build);
            page.Add(add);

            foreach (var water in waters)
            {
                var w = water;
                var bodies = w.GetComponentsInChildren<TerraForgeWaterBody>(true);
                var section = new TfSection("water", "w" + w.name, TfKind.World, w.name, () => $"{bodies.Length} lakes and rivers", true);
                var body = section.Body;
                var row = TfUi.Row(6);
                row.style.alignItems = Align.Center;
                var from = TfUi.Hint("From " + (w.waterJson != null ? w.waterJson.name : "no file"));
                from.style.flexGrow = 1;
                var again = TfUi.Button("Build again", "Reads water.json again and remakes every lake and river. Changes you made to them here are lost.", () =>
                {
                    w.Build();
                    status = $"Built {w.name} again from {w.waterJson.name}.";
                    RebuildPage();
                }, TfButtonStyle.Quiet);
                again.SetEnabled(w.waterJson != null);
                TfUi.Add(row, from, TfUi.Button("Select", "Selects it in the Hierarchy.", () => Selection.activeGameObject = w.gameObject, TfButtonStyle.Quiet), again);
                body.Add(row);
                foreach (var wb in bodies)
                {
                    var b = wb;
                    var line = TfUi.Row(6);
                    line.style.alignItems = Align.Center;
                    line.style.marginTop = 4f;
                    var name = TfUi.Text((b.isRiver ? "River: " : "Lake: ") + b.name, TfUi.BodySize, TfUi.Pal.text);
                    name.style.flexGrow = 1;
                    var style = TfUi.Choice("", "Realistic water, or the painted ink look.", new List<string> { "Realistic", "Ink" }, b.look.IsInk ? 1 : 0, i =>
                    {
                        Undo.RecordObject(b, "Water style");
                        b.look.style = i == 1 ? "ink" : "realistic";
                        b.Apply();
                        EditorUtility.SetDirty(b);
                    });
                    style.style.width = 120f;
                    TfUi.Add(line, name, style, TfUi.Button("Edit", "Selects it so the Inspector shows its colours, waves and foam.", () => Selection.activeGameObject = b.gameObject, TfButtonStyle.Quiet));
                    body.Add(line);
                }
                page.Add(section);
            }

            var tips = new TfSection("water", "ripples", TfKind.More, "Ripples and stones in your game", () => "For game code");
            tips.Body.Add(TfUi.Hint("Game code can drop and skip stones with TerraForgeRipples, for example:"));
            var code = TfUi.Text("TerraForgeRipples.AddImpact(point, 0.6f);", TfUi.BodySize, TfUi.Pal.text);
            code.style.unityFontStyleAndWeight = FontStyle.Bold;
            code.style.marginTop = 4f;
            tips.Body.Add(code);
            tips.Body.Add(TfUi.Hint("The step-by-step guide shows a full example. The Skipping stone effect on the Particle effects page makes the splashes."));
            page.Add(tips);
            return page;
        }

        // ---------- Pictures ----------

        static List<string> PictureLists() => AssetDatabase.FindAssets("terraforge-images").Select(AssetDatabase.GUIDToAssetPath)
            .Where(p => p.EndsWith("terraforge-images.json", StringComparison.OrdinalIgnoreCase)).ToList();

        string PicturesSignature() => PictureLists().Count + "|" + HasType("UnityEditor.U2D.Sprites.SpriteDataProviderFactories");

        VisualElement PicturesPageNative()
        {
            var p = TfUi.Pal;
            var page = new VisualElement();
            var card = TfUi.Card();
            var lists = PictureLists();
            card.Add(TfUi.Text(lists.Count == 0 ? "No TerraForge pictures in this project yet" : "TerraForge picture folders", TfUi.HeadingSize, p.text, bold: true));
            card.Add(TfUi.Hint("Pictures and sprite sheets exported from TerraForge are set up by themselves when their folder lands in Assets: the right texture settings, and sheets cut into frames."));
            foreach (var list in lists)
            {
                string folder = Path.GetDirectoryName(list).Replace('\\', '/');
                var row = TfUi.Row(6);
                row.style.alignItems = Align.Center;
                row.style.marginTop = 6f;
                var name = TfUi.Text(folder, TfUi.BodySize, p.text);
                name.style.flexGrow = 1;
                name.style.flexShrink = 1;
                TfUi.Add(row, name,
                    TfUi.Button("Show", "Shows the folder in the Project window.", () => EditorGUIUtility.PingObject(AssetDatabase.LoadAssetAtPath<DefaultAsset>(folder)), TfButtonStyle.Quiet),
                    TfUi.Button("Set up again", "Imports the folder again, so every picture gets TerraForge's settings back.", () =>
                    {
                        AssetDatabase.ImportAsset(folder, ImportAssetOptions.ImportRecursive | ImportAssetOptions.ForceUpdate);
                        status = $"Imported {folder} again.";
                    }, TfButtonStyle.Normal));
                card.Add(row);
            }
            page.Add(card);
            if (!HasType("UnityEditor.U2D.Sprites.SpriteDataProviderFactories"))
            {
                page.Add(TfUi.Space(6));
                page.Add(TfUi.Notice("Sprite sheets need Unity's 2D Sprite package to be cut into frames.", TfNotice.Info,
                    TfUi.Button("Add 2D Sprite", "Adds Unity's 2D Sprite package through the Package Manager.", () => AddPackage("com.unity.2d.sprite"), TfButtonStyle.Primary, TfIcon.Picture)));
            }
            return page;
        }
    }
}
