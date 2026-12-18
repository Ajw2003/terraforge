using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using UnityEditor;
using UnityEngine;

namespace TerraForge.EditorTools
{
    /// <summary>
    /// TerraForge's ready-made effects, shipped in this package (EffectPresets~) exactly as the app
    /// exports them; a test in crates/tf_fx keeps the copies the same as the app's presets. Making
    /// one copies it into the project and builds it with the same builder as an exported effect.
    /// </summary>
    public static class EffectPresets
    {
        public const string Folder = "Assets/TerraForge/Effects";

        [Serializable]
        public class Entry
        {
            public string label = "";
            public string help = "";
            public string folder = "";
            public string file = "";
        }

        [Serializable]
        class Index { public Entry[] presets = new Entry[0]; }

        static string Root => TerraForgeWindow.PackageRoot() is string root ? Path.Combine(root, "EffectPresets~") : null;

        public static List<Entry> All()
        {
            string root = Root;
            string index = root != null ? Path.Combine(root, "presets.json") : null;
            if (index == null || !File.Exists(index)) return new List<Entry>();
            var read = JsonUtility.FromJson<Index>(File.ReadAllText(index));
            return read?.presets?.Where(e => File.Exists(Path.Combine(root, e.folder, e.file))).ToList() ?? new List<Entry>();
        }

        /// <summary>Copy a preset into the project, build it, and return the prefab.</summary>
        public static GameObject Make(Entry preset)
        {
            string source = Path.Combine(Root, preset.folder);
            SkeletonMaker.EnsureFolder(Folder);
            string target = AssetDatabase.GenerateUniqueAssetPath($"{Folder}/{SkeletonMaker.Safe(preset.label)}");
            SkeletonMaker.EnsureFolder(target);
            string full = Path.GetFullPath(target);
            foreach (string file in Directory.GetFiles(source))
            {
                string name = Path.GetFileName(file);
                if (name.EndsWith(".txt", StringComparison.OrdinalIgnoreCase)) continue;
                File.Copy(file, Path.Combine(full, name), true);
            }
            AssetDatabase.ImportAsset(target, ImportAssetOptions.ImportRecursive | ImportAssetOptions.ForceSynchronousImport);
            return EffectImportMenu.Build($"{target}/{preset.file}");
        }

        /// <summary>Effect prefabs in the project: prefabs whose root has a TerraForgeEffect.</summary>
        public static List<GameObject> Prefabs()
        {
            var found = new List<GameObject>();
            foreach (string guid in AssetDatabase.FindAssets("t:Prefab"))
            {
                string path = AssetDatabase.GUIDToAssetPath(guid);
                if (!path.StartsWith("Assets/")) continue;
                var go = AssetDatabase.LoadAssetAtPath<GameObject>(path);
                if (go != null && go.GetComponent<TerraForgeEffect>() != null) found.Add(go);
                if (found.Count >= 60) break;
            }
            return found.OrderBy(g => g.name).ToList();
        }

        /// <summary>Put an effect prefab in the scene: on the selected object, or where the Scene view looks.</summary>
        public static GameObject Place(GameObject prefab)
        {
            var go = (GameObject)PrefabUtility.InstantiatePrefab(prefab);
            Undo.RegisterCreatedObjectUndo(go, "Add effect");
            var on = Selection.activeTransform;
            if (on != null && on.GetComponentInParent<TerraForgeEffect>() == null)
            {
                go.transform.position = on.position;
            }
            else if (SceneView.lastActiveSceneView != null)
            {
                go.transform.position = SceneView.lastActiveSceneView.pivot;
            }
            Selection.activeGameObject = go;
            return go;
        }

        /// <summary>The effect the selection belongs to: the TerraForge effect root, or the top Particle System.</summary>
        public static GameObject RootOf(GameObject go)
        {
            if (go == null) return null;
            var fx = go.GetComponentInParent<TerraForgeEffect>();
            if (fx != null) return fx.gameObject;
            Transform top = null;
            for (var t = go.transform; t != null; t = t.parent)
                if (t.GetComponent<ParticleSystem>() != null) top = t;
            return top != null ? top.gameObject : null;
        }
    }
}
