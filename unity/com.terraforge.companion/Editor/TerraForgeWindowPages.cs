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
    /// The sample scene and project setup helpers, plus the tutorials read from
    /// Documentation~/Tutorials.md.
    /// </summary>
    public partial class TerraForgeWindow
    {
        TextAsset waterFile;
        TextAsset effectFile;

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
            if (!GroundOverlap.ConfirmImport(plan, out string stopped))
                return stopped;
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

        static string CurrentLookName(TerraForgeLook look)
        {
            if (look.settings == null) return "none";
            string json = look.settings.ToJson();
            foreach (LookPreset p in Enum.GetValues(typeof(LookPreset)))
                if (LookPresets.Settings(p).ToJson() == json) return LookPresets.Label(p);
            return "your own settings";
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
