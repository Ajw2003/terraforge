using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using TerraForge.Weather;
using UnityEditor;
using UnityEngine;

namespace TerraForge.EditorTools
{
    /// <summary>What a sound import will make, worked out before anything changes (shown as the preview).</summary>
    public class SoundPlan
    {
        /// <summary>sound.json, as stored (relative to the project when it is inside it).</summary>
        public string path;
        public SoundFile file;
        public readonly List<string> willMake = new List<string>();
        public readonly List<string> problems = new List<string>();
        /// <summary>The "TerraForge Sounds" object an earlier import of the same sound.json made.</summary>
        public GameObject replaces;
        public bool CanImport => file != null && problems.Count == 0;

        /// <summary>The folder sound.json is in; sound files are named relative to it.</summary>
        public string Folder => Path.GetDirectoryName(SceneImporter.FullPath(path));
    }

    /// <summary>
    /// Brings TerraForge's sound.json into the open Unity scene: a "TerraForge Sounds" object with one
    /// child per placed sound (a 3D Audio Source that fades like TerraForge's) and a "Weather sound"
    /// child whose layers follow the weather. The sound files are copied into
    /// Assets/TerraForge/Sounds/&lt;bundle name&gt; when they are outside the project.
    /// </summary>
    public static class SoundImporter
    {
        public const string RootName = "TerraForge Sounds";
        public const string SoundsFolder = SceneImporter.GeneratedRoot + "/Sounds";

        /// <summary>Reads sound.json (or the folder that holds it) and lists what an import will make. Changes nothing.</summary>
        public static SoundPlan Plan(string fileOrFolder)
        {
            string full = SceneImporter.FullPath(fileOrFolder);
            if (Directory.Exists(full)) full = Path.Combine(full, SoundFile.FileName);
            var plan = new SoundPlan { path = SceneImporter.StoredPath(full) };
            if (!File.Exists(full))
            {
                plan.problems.Add($"There is no {SoundFile.FileName} here. Pick the folder TerraForge's File > Export sound for Unity made.");
                return plan;
            }
            try
            {
                plan.file = SoundFile.Parse(File.ReadAllText(full));
            }
            catch (Exception e)
            {
                plan.problems.Add(e.Message);
                return plan;
            }
            SoundFile f = plan.file;
            string folder = plan.Folder;

            int files = 0;
            void Check(string relative, string what)
            {
                string p = SceneImporter.FullPath(SceneBundle.Resolve(folder, relative) ?? "");
                if (string.IsNullOrEmpty(relative) || !File.Exists(p))
                    plan.problems.Add($"The sound file for {what} is missing ({relative}).");
                else
                    files++;
            }

            if (f.sounds.Count > 0)
            {
                plan.willMake.Add($"Placed sounds: {f.sounds.Count}, each a GameObject with a 3D Audio Source you can move");
                foreach (var s in f.sounds.Take(8))
                    plan.willMake.Add($"Sound: {Label(s)} ({Path.GetFileName(s.file)}), full within {s.near:0.#} m, silent past {s.far:0.#} m{(s.loop ? ", loops" : ", plays when started")}");
                if (f.sounds.Count > 8)
                    plan.willMake.Add($"... and {f.sounds.Count - 8} more placed sounds");
            }
            else
                plan.willMake.Add("Placed sounds: none in this export");
            foreach (var s in f.sounds)
                Check(s.file, $"\"{Label(s)}\"");

            var layers = f.ambience.layers;
            if (layers.Count > 0)
            {
                plan.willMake.Add($"Weather sound: {string.Join(", ", layers.Select(l => l.layer))}, getting louder and quieter with the weather"
                    + (f.ambience.on ? "" : " (turned off in TerraForge, so it starts silent)"));
                int rivers = f.ambience.waterSpots.Count(w => w.kind != "lake");
                if (f.ambience.waterSpots.Count > 0)
                    plan.willMake.Add($"Water sound near {rivers} river spots and {f.ambience.waterSpots.Count - rivers} lake spots");
                if (TerraForgeFind.All<TerraForgeWeather>().Length == 0)
                    plan.willMake.Add("This Unity scene has no TerraForge sky and weather yet, so the weather sound plays as a calm, clear day until you add it");
            }
            else
                plan.willMake.Add("Weather sound: none in this export");
            foreach (var l in layers)
                Check(l.file, $"the {l.layer} layer");

            if (files > 0 && !plan.path.StartsWith("Assets/"))
                plan.willMake.Add($"Sound files: {files}, copied into {SoundsFolder}");

            var earlier = TerraForgeFind.All<TerraForgeWeatherSound>()
                .FirstOrDefault(w => !string.IsNullOrEmpty(w.importedFrom) && SceneImporter.FullPath(w.importedFrom) == SceneImporter.FullPath(plan.path));
            if (earlier != null)
                plan.replaces = earlier.transform.parent != null && earlier.transform.parent.name == RootName ? earlier.transform.parent.gameObject : earlier.gameObject;
            return plan;
        }

        static string Label(SoundFile.Placed s) => string.IsNullOrEmpty(s.name) ? $"sound {s.id}" : s.name;

        /// <summary>
        /// Imports on its own, as one undo step. Replaces what an earlier import of the same sound.json made,
        /// keeping it where it was; otherwise the new object goes under <paramref name="parent"/> (may be null).
        /// </summary>
        public static GameObject Import(SoundPlan plan, Transform parent)
        {
            if (!plan.CanImport)
                throw new InvalidOperationException("This sound export has problems; fix them before importing.");
            Undo.IncrementCurrentGroup();
            int group = Undo.GetCurrentGroup();
            if (plan.replaces != null)
            {
                parent = plan.replaces.transform.parent;
                Undo.DestroyObjectImmediate(plan.replaces);
            }
            string bundle = Path.GetFileName(plan.Folder.TrimEnd('/', '\\'));
            var root = Build(plan, parent, bundle);
            Undo.CollapseUndoOperations(group);
            Undo.SetCurrentGroupName("Import TerraForge sound");
            Selection.activeGameObject = root;
            return root;
        }

        /// <summary>
        /// Makes the "TerraForge Sounds" object inside the undo group that is open (the scene import's, or Import's).
        /// Replaces nothing itself.
        /// </summary>
        public static GameObject Build(SoundPlan plan, Transform parent, string bundleName)
        {
            SoundFile f = plan.file;
            string folder = plan.Folder;
            string assetFolder = SoundsFolder + "/" + SceneImporter.SafeName(bundleName);
            var clips = new Dictionary<string, AudioClip>();

            var root = new GameObject(RootName);
            if (parent != null) root.transform.SetParent(parent, false);

            foreach (var s in f.sounds)
            {
                var go = new GameObject("Sound: " + Label(s));
                go.transform.SetParent(root.transform, false);
                go.transform.position = TerraForgeSpace.ToUnity(s.position);
                var audio = go.AddComponent<AudioSource>();
                audio.clip = ClipFor(SceneBundle.Resolve(folder, s.file), assetFolder, clips);
                var sound = go.AddComponent<TerraForgeSound>();
                sound.id = s.id;
                sound.file = s.file;
                sound.volume = s.volume;
                sound.near = s.near;
                sound.far = s.far;
                sound.loop = s.loop;
                sound.curve = s.curve.ToArray();
                sound.Apply();
            }

            var weatherGo = new GameObject("Weather sound");
            weatherGo.transform.SetParent(root.transform, false);
            var weather = weatherGo.AddComponent<TerraForgeWeatherSound>();
            weather.importedFrom = plan.path;
            weather.on = f.ambience.on;
            foreach (var l in f.ambience.layers)
            {
                var audio = weatherGo.AddComponent<AudioSource>();
                audio.clip = ClipFor(SceneBundle.Resolve(folder, l.file), assetFolder, clips);
                audio.loop = true;
                audio.playOnAwake = true;
                audio.spatialBlend = 0f;
                audio.dopplerLevel = 0f;
                audio.volume = 0f; // glides up to the weather's level once the game runs
                weather.layers.Add(new TerraForgeWeatherSound.Layer { layer = l.layer, source = audio, volume = Mathf.Clamp01(l.volume) });
            }
            foreach (var w in f.ambience.waterSpots)
                weather.waterSpots.Add(new TerraForgeWeatherSound.WaterSpot { kind = w.kind, position = TerraForgeSpace.ToUnity(w.position) });

            Undo.RegisterCreatedObjectUndo(root, "Import TerraForge sound");
            return root;
        }

        /// <summary>
        /// A sound file as an AudioClip in the project. A file outside Assets is copied into
        /// <paramref name="assetFolder"/> first (replacing an earlier copy). Null, with a notice, when it can't be read.
        /// </summary>
        public static AudioClip ClipFor(string path, string assetFolder, Dictionary<string, AudioClip> cache)
        {
            if (string.IsNullOrEmpty(path)) return null;
            string full = SceneImporter.FullPath(path);
            if (cache.TryGetValue(full, out AudioClip known)) return known;
            AudioClip clip = null;
            if (File.Exists(full))
            {
                string stored = SceneImporter.StoredPath(full);
                if (!stored.StartsWith("Assets/"))
                {
                    stored = SceneImporter.EnsureFolder(assetFolder) + "/" + Path.GetFileName(full);
                    File.Copy(full, SceneImporter.FullPath(stored), true);
                    AssetDatabase.ImportAsset(stored, ImportAssetOptions.ForceSynchronousImport | ImportAssetOptions.ForceUpdate);
                }
                clip = AssetDatabase.LoadAssetAtPath<AudioClip>(stored);
            }
            if (clip == null)
                TerraForgeNotices.Add($"Unity could not open the sound file {Path.GetFileName(full)}, so it is left silent. Unity reads WAV, OGG, MP3 and AIFF files.");
            cache[full] = clip;
            return clip;
        }
    }
}
