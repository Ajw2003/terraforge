using System.Collections.Generic;
using System.IO;
using TerraForge.Look;
using UnityEditor;
using UnityEngine;
using UnityEngine.Rendering;
using UnityEngine.Rendering.Universal;

namespace TerraForge.EditorTools
{
    /// <summary>
    /// TerraForge > Set up URP for TerraForge: the URP steps from docs/WATER.md and docs/LOOKS.md
    /// in one click, with Undo.
    ///
    /// With no URP asset in the project it makes one, with a Universal Renderer, under
    /// Assets/Settings/TerraForge and uses it for Graphics and every quality level. Otherwise it
    /// changes the URP asset in Graphics and every URP asset a quality level uses. On each asset
    /// it turns on Depth Texture and Opaque Texture, and on each Universal Renderer the asset uses
    /// it sets Depth Texture Mode to After Opaques and adds the TerraForge Look feature if missing.
    /// </summary>
    public static class SetupUrp
    {
        public const string MenuPath = "TerraForge/Set up URP for TerraForge";
        const string NewFolder = "Assets/Settings/TerraForge";
        const string PostProcessDataPath =
            "Packages/com.unity.render-pipelines.universal/Runtime/Data/PostProcessData.asset";

        [MenuItem(MenuPath, false, 0)]
        static void Menu()
        {
            var changes = Run();
            string text = changes.Count == 0
                ? "The project was already set up for TerraForge. Nothing changed."
                : "Done:\n\n- " + string.Join("\n- ", changes) + "\n\nEdit > Undo takes it back.";
            Debug.Log("TerraForge: " + text.Replace("\n\n", " ").Replace("\n- ", " "));
            if (!Application.isBatchMode)
                EditorUtility.DisplayDialog("Set up URP for TerraForge", text, "OK");
        }

        /// <summary>Set the project up. Returns one line for each thing that changed.</summary>
        public static List<string> Run()
        {
            var changes = new List<string>();
            Undo.SetCurrentGroupName("Set up URP for TerraForge");
            int group = Undo.GetCurrentGroup();

            var assets = UsedUrpAssets();
            if (assets.Count == 0)
                assets.Add(CreateUrpAsset(changes));

            var touched = new HashSet<Object>();
            foreach (var asset in assets)
            {
                if (!asset.supportsCameraDepthTexture || !asset.supportsCameraOpaqueTexture)
                {
                    Undo.RecordObject(asset, "Set up URP for TerraForge");
                    if (!asset.supportsCameraDepthTexture)
                    {
                        asset.supportsCameraDepthTexture = true;
                        changes.Add($"Turned on Depth Texture in {asset.name}.");
                    }
                    if (!asset.supportsCameraOpaqueTexture)
                    {
                        asset.supportsCameraOpaqueTexture = true;
                        changes.Add($"Turned on Opaque Texture in {asset.name}.");
                    }
                    touched.Add(asset);
                }

                foreach (var data in Renderers(asset))
                {
                    if (data == null || touched.Contains(data)) continue;
                    if (data.copyDepthMode == CopyDepthMode.AfterTransparents)
                    {
                        Undo.RecordObject(data, "Set up URP for TerraForge");
                        data.copyDepthMode = CopyDepthMode.AfterOpaques;
                        changes.Add($"Set Depth Texture Mode to After Opaques in {data.name}.");
                        touched.Add(data);
                    }
                    if (AddLookFeature(data))
                    {
                        changes.Add($"Added the TerraForge Look feature to {data.name}.");
                        touched.Add(data);
                    }
                }
            }

            foreach (var obj in touched) EditorUtility.SetDirty(obj);
            if (touched.Count > 0) AssetDatabase.SaveAssets();
            Undo.CollapseUndoOperations(group);
            return changes;
        }

        /// <summary>The URP assets that Graphics and the quality levels use, without repeats.</summary>
        public static List<UniversalRenderPipelineAsset> UsedUrpAssets()
        {
            var found = new List<UniversalRenderPipelineAsset>();
            void Add(Object obj)
            {
                if (obj is UniversalRenderPipelineAsset urp && !found.Contains(urp)) found.Add(urp);
            }
            Add(GraphicsSettings.defaultRenderPipeline);
            var levels = QualityLevels(out _);
            if (levels != null)
                for (int i = 0; i < levels.arraySize; i++)
                    Add(levels.GetArrayElementAtIndex(i).FindPropertyRelative("customRenderPipeline")?.objectReferenceValue);
            return found;
        }

        /// <summary>Every Universal Renderer in the asset's renderer list.</summary>
        public static List<UniversalRendererData> Renderers(UniversalRenderPipelineAsset asset)
        {
            var list = new List<UniversalRendererData>();
            var so = new SerializedObject(asset);
            var prop = so.FindProperty("m_RendererDataList");
            if (prop == null) return list;
            for (int i = 0; i < prop.arraySize; i++)
                if (prop.GetArrayElementAtIndex(i).objectReferenceValue is UniversalRendererData data && !list.Contains(data))
                    list.Add(data);
            return list;
        }

        static SerializedProperty QualityLevels(out SerializedObject settings)
        {
            settings = null;
            var all = AssetDatabase.LoadAllAssetsAtPath("ProjectSettings/QualitySettings.asset");
            if (all == null || all.Length == 0) return null;
            settings = new SerializedObject(all[0]);
            return settings.FindProperty("m_QualitySettings");
        }

        static UniversalRenderPipelineAsset CreateUrpAsset(List<string> changes)
        {
            if (!AssetDatabase.IsValidFolder("Assets/Settings")) AssetDatabase.CreateFolder("Assets", "Settings");
            if (!AssetDatabase.IsValidFolder(NewFolder)) AssetDatabase.CreateFolder("Assets/Settings", "TerraForge");

            var data = ScriptableObject.CreateInstance<UniversalRendererData>();
            data.postProcessData = AssetDatabase.LoadAssetAtPath<PostProcessData>(PostProcessDataPath);
            data.copyDepthMode = CopyDepthMode.AfterOpaques;
            string dataPath = AssetDatabase.GenerateUniqueAssetPath(Path.Combine(NewFolder, "TerraForge URP Renderer.asset").Replace('\\', '/'));
            AssetDatabase.CreateAsset(data, dataPath);
            Undo.RegisterCreatedObjectUndo(data, "Set up URP for TerraForge");

            var asset = UniversalRenderPipelineAsset.Create(data);
            asset.supportsCameraDepthTexture = true;
            asset.supportsCameraOpaqueTexture = true;
            string assetPath = AssetDatabase.GenerateUniqueAssetPath(Path.Combine(NewFolder, "TerraForge URP.asset").Replace('\\', '/'));
            AssetDatabase.CreateAsset(asset, assetPath);
            Undo.RegisterCreatedObjectUndo(asset, "Set up URP for TerraForge");
            changes.Add($"Made a URP asset and renderer in {NewFolder}.");

            var graphics = GraphicsSettings.GetGraphicsSettings();
            Undo.RecordObject(graphics, "Set up URP for TerraForge");
            GraphicsSettings.defaultRenderPipeline = asset;
            changes.Add("Set it as the render pipeline in Project Settings > Graphics.");

            var levels = QualityLevels(out var quality);
            if (levels != null && levels.arraySize > 0)
            {
                Undo.RecordObject(quality.targetObject, "Set up URP for TerraForge");
                for (int i = 0; i < levels.arraySize; i++)
                {
                    var rp = levels.GetArrayElementAtIndex(i).FindPropertyRelative("customRenderPipeline");
                    if (rp != null) rp.objectReferenceValue = asset;
                }
                quality.ApplyModifiedProperties();
                changes.Add("Set it on every quality level in Project Settings > Quality.");
            }
            AssetDatabase.SaveAssets();
            return asset;
        }

        /// <summary>True when a renderer the project uses has no TerraForge Look feature yet.</summary>
        public static bool LookFeatureMissing()
        {
            foreach (var asset in UsedUrpAssets())
                foreach (var data in Renderers(asset))
                {
                    if (data == null) continue;
                    bool has = false;
                    foreach (var f in data.rendererFeatures)
                        if (f is TerraForgeLookFeature) has = true;
                    if (!has) return true;
                }
            return false;
        }

        /// <summary>Add the TerraForge Look feature to a renderer, as URP's own Add Renderer Feature does.</summary>
        static bool AddLookFeature(UniversalRendererData data)
        {
            foreach (var f in data.rendererFeatures)
                if (f is TerraForgeLookFeature) return false;

            var feature = ScriptableObject.CreateInstance<TerraForgeLookFeature>();
            feature.name = "TerraForge Look";
            Undo.RegisterCreatedObjectUndo(feature, "Set up URP for TerraForge");
            Undo.RecordObject(data, "Set up URP for TerraForge");
            if (EditorUtility.IsPersistent(data)) AssetDatabase.AddObjectToAsset(feature, data);
            AssetDatabase.TryGetGUIDAndLocalFileIdentifier(feature, out string _, out long localId);

            var so = new SerializedObject(data);
            var features = so.FindProperty("m_RendererFeatures");
            var map = so.FindProperty("m_RendererFeatureMap");
            features.arraySize++;
            features.GetArrayElementAtIndex(features.arraySize - 1).objectReferenceValue = feature;
            map.arraySize++;
            map.GetArrayElementAtIndex(map.arraySize - 1).longValue = localId;
            so.ApplyModifiedProperties();
            data.SetDirty();
            return true;
        }
    }
}
