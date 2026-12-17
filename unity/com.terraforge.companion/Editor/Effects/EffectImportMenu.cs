using System;
using System.IO;
using System.Linq;
using UnityEditor;
using UnityEngine;

namespace TerraForge.EditorTools
{
    /// <summary>
    /// Assets > TerraForge > Build particle effect: turns a TerraForge effect export
    /// (&lt;name&gt;.effect.json with its pictures and shapes) into a prefab next to it.
    /// Building again replaces the prefab and its materials.
    /// </summary>
    public static class EffectImportMenu
    {
        const string MenuPath = "Assets/TerraForge/Build particle effect";

        [MenuItem(MenuPath, true)]
        static bool CanBuild() => SelectedEffectPath() != null;

        [MenuItem(MenuPath, false, 20)]
        static void BuildSelected()
        {
            string path = SelectedEffectPath();
            if (path == null)
                return;
            try
            {
                var prefab = Build(path);
                Selection.activeObject = prefab;
                EditorGUIUtility.PingObject(prefab);
            }
            catch (Exception e)
            {
                EditorUtility.DisplayDialog("TerraForge effect", e.Message, "OK");
            }
        }

        static string SelectedEffectPath()
        {
            var obj = Selection.activeObject;
            if (obj == null)
                return null;
            string path = AssetDatabase.GetAssetPath(obj);
            return path.EndsWith(EffectFile.Extension, StringComparison.OrdinalIgnoreCase) ? path : null;
        }

        /// <summary>Build the prefab for the effect at <paramref name="assetPath"/> (inside Assets) and return it.</summary>
        public static GameObject Build(string assetPath)
        {
            var effect = EffectFile.Read(assetPath);
            string folder = Path.GetDirectoryName(assetPath).Replace('\\', '/');
            string stem = Path.GetFileName(assetPath);
            stem = stem.Substring(0, stem.Length - EffectFile.Extension.Length);

            var builder = new EffectBuilder
            {
                loadTexture = name => AssetDatabase.LoadAssetAtPath<Texture2D>($"{folder}/{name}"),
                loadMesh = name => AssetDatabase.LoadAllAssetsAtPath($"{folder}/{name}").OfType<Mesh>().FirstOrDefault(),
                findMaterial = FindMaterial,
            };

            GameObject root = builder.Build(effect);
            try
            {
                // Materials the build made go in their own folder, replaced on each build.
                string materials = $"{folder}/{stem} materials";
                if (AssetDatabase.IsValidFolder(materials))
                    AssetDatabase.DeleteAsset(materials);
                if (builder.madeMaterials.Count > 0)
                {
                    AssetDatabase.CreateFolder(folder, $"{stem} materials");
                    foreach (var m in builder.madeMaterials)
                        AssetDatabase.CreateAsset(m, AssetDatabase.GenerateUniqueAssetPath($"{materials}/{Safe(m.name)}.mat"));
                }
                string prefabPath = $"{folder}/{stem}.prefab";
                var prefab = PrefabUtility.SaveAsPrefabAsset(root, prefabPath, out bool saved);
                if (!saved || prefab == null)
                    throw new IOException($"Could not save {prefabPath}.");

                foreach (string note in effect.notes.Concat(builder.problems))
                    Debug.Log($"TerraForge effect \"{effect.name}\": {note}", prefab);
                return prefab;
            }
            finally
            {
                UnityEngine.Object.DestroyImmediate(root);
            }
        }

        // A material made in TerraForge's Materials mode and set up in Unity has the same name.
        static Material FindMaterial(string name)
        {
            foreach (string guid in AssetDatabase.FindAssets($"t:Material {name}"))
            {
                var m = AssetDatabase.LoadAssetAtPath<Material>(AssetDatabase.GUIDToAssetPath(guid));
                if (m != null && m.name == name)
                    return m;
            }
            return null;
        }

        static string Safe(string name)
        {
            foreach (char c in Path.GetInvalidFileNameChars())
                name = name.Replace(c, '_');
            return name;
        }
    }
}
