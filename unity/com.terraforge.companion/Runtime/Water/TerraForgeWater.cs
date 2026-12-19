using UnityEngine;
using UnityEngine.Rendering;

namespace TerraForge
{
    /// <summary>
    /// Builds TerraForge's lakes and rivers from water.json, one child object per body, each
    /// drawn with the TerraForge/Water shader. Wind, rain, sky, fog and the clock come from
    /// TerraForgeWeather, so the water reacts to the weather as it does in TerraForge.
    ///
    /// URP setup: TerraForge > Set up URP for TerraForge turns on Depth Texture and Opaque Texture
    /// and makes the renderer copy depth after opaques, so the water can look through itself.
    /// See docs/WATER.md, "Unity".
    /// </summary>
    [ExecuteAlways]
    [AddComponentMenu("TerraForge/TerraForge Water")]
    public class TerraForgeWater : MonoBehaviour
    {
        [Tooltip("water.json exported from TerraForge (File > Export water for Unity).")]
        public TextAsset waterJson;

        [Tooltip("Usually found by itself: TerraForge/Water.")]
        public Shader waterShader;

        void Reset() => FindShader();

        void OnValidate() => FindShader();

        void FindShader()
        {
            if (waterShader == null) waterShader = Shader.Find("TerraForge/Water");
        }

        void OnEnable()
        {
            FindShader();
            if (waterJson != null && GetComponentsInChildren<TerraForgeWaterBody>(true).Length == 0)
                Build();
        }

        void Update()
        {
            TerraForgeRipples.Apply();
#if UNITY_EDITOR
            WarnIfDepthUnavailable(this);
#endif
        }

        /// <summary>Destroy a mesh or material made in code, never an asset from the project.</summary>
#if !UNITY_EDITOR
        // The meshes and materials made while the game runs. Anything else (assets, and the
        // ones saved with the scene) belongs to Unity and is left alone.
        static readonly System.Collections.Generic.HashSet<Object> madeInPlayer =
            new System.Collections.Generic.HashSet<Object>();
#endif

        static T Generated<T>(T obj) where T : Object
        {
#if !UNITY_EDITOR
            madeInPlayer.Add(obj);
#endif
            return obj;
        }

        static void DestroyGenerated(Object obj)
        {
            if (obj == null) return;
#if UNITY_EDITOR
            if (UnityEditor.EditorUtility.IsPersistent(obj)) return;
#else
            if (!madeInPlayer.Remove(obj)) return;
#endif
            if (Application.isPlaying) Destroy(obj);
            else DestroyImmediate(obj);
        }

#if UNITY_EDITOR
        static bool warned;

        /// <summary>
        /// The water needs the scene's depth before it draws. Says so once per editor session when
        /// the active URP renderer gives no depth texture, or copies depth only after transparents
        /// (the default for new renderers), where the water would look flat in the Game view.
        /// </summary>
        static void WarnIfDepthUnavailable(Object context)
        {
            if (warned) return;
            string problem = DepthProblem();
            if (problem == null) return;
            warned = true;
            Debug.LogWarning($"TerraForge Water: {problem} The water will look flat in the Game view. " +
                             "Use TerraForge > Set up URP for TerraForge to fix it.", context);
        }

        /// <summary>What stops the water reading depth, or null when all is well.</summary>
        public static string DepthProblem()
        {
            var asset = GraphicsSettings.currentRenderPipeline as UnityEngine.Rendering.Universal.UniversalRenderPipelineAsset;
            if (asset == null) return "the project does not use URP.";
            if (!asset.supportsCameraDepthTexture) return "Depth Texture is off in the URP asset.";
            if (!asset.supportsCameraOpaqueTexture) return "Opaque Texture is off in the URP asset.";
            var so = new UnityEditor.SerializedObject(asset);
            var list = so.FindProperty("m_RendererDataList");
            var index = so.FindProperty("m_DefaultRendererIndex");
            if (list == null || index == null || index.intValue < 0 || index.intValue >= list.arraySize) return null;
            var data = list.GetArrayElementAtIndex(index.intValue).objectReferenceValue
                as UnityEngine.Rendering.Universal.UniversalRendererData;
            if (data != null && data.copyDepthMode == UnityEngine.Rendering.Universal.CopyDepthMode.AfterTransparents)
                return $"the renderer {data.name} copies depth after transparents.";
            return null;
        }
#endif

        /// <summary>Remove the old water and build it again from the file.</summary>
        [ContextMenu("Build water from file")]
        public void Build()
        {
            if (waterJson == null)
            {
                Debug.LogWarning("TerraForge Water: pick a water.json file first.", this);
                return;
            }
            LoadJson(waterJson.text);
        }

        /// <summary>Build the lakes and rivers in water.json text.</summary>
        public void LoadJson(string json)
        {
            FindShader();
            var file = WaterFile.FromJson(json);
            foreach (var old in GetComponentsInChildren<TerraForgeWaterBody>(true))
            {
                // The mesh and material were made by an earlier build; free them with the object.
                var filter = old.GetComponent<MeshFilter>();
                if (filter != null) DestroyGenerated(filter.sharedMesh);
                var oldRenderer = old.GetComponent<MeshRenderer>();
                if (oldRenderer != null) DestroyGenerated(oldRenderer.sharedMaterial);
                DestroyImmediate(old.gameObject);
            }
            foreach (var body in file.bodies)
            {
                var go = new GameObject(string.IsNullOrEmpty(body.name) ? "Water" : body.name);
                go.transform.SetParent(transform, false);
                go.AddComponent<MeshFilter>().sharedMesh = BuildMesh(body);
                var mr = go.AddComponent<MeshRenderer>();
                mr.shadowCastingMode = ShadowCastingMode.Off;
                mr.receiveShadows = false;
                if (waterShader != null) mr.sharedMaterial = Generated(new Material(waterShader) { name = body.name });
                var b = go.AddComponent<TerraForgeWaterBody>();
                b.look = body.look;
                b.isRiver = body.IsRiver;
                b.id = body.id;
                b.meshSpacing = WaterMath.MeshSpacing(body.mesh.positions, body.mesh.indices);
                b.Apply();
            }
        }

        /// <summary>
        /// The water surface in Unity space: positions turned with Unity = (-x, y, z) and the
        /// triangles' winding flipped, as for every TerraForge mesh. Flow stays in TerraForge
        /// space (uv0) because the shader works in TerraForge space; depth goes in uv1.x.
        /// </summary>
        public static Mesh BuildMesh(WaterBodyData body)
        {
            var m = body.mesh;
            int n = m.positions.Length / 3;
            var vertices = new Vector3[n];
            var flow = new Vector2[n];
            var depth = new Vector2[n];
            for (int i = 0; i < n; i++)
            {
                vertices[i] = TerraForgeSpace.ToUnity(new Vector3(m.positions[3 * i], m.positions[3 * i + 1], m.positions[3 * i + 2]));
                if (m.flow.Length >= 2 * n) flow[i] = new Vector2(m.flow[2 * i], m.flow[2 * i + 1]);
                if (m.depth.Length >= n) depth[i] = new Vector2(m.depth[i], 0f);
            }
            var tris = new int[m.indices.Length];
            for (int t = 0; t + 2 < tris.Length; t += 3)
            {
                tris[t] = m.indices[t];
                tris[t + 1] = m.indices[t + 2];
                tris[t + 2] = m.indices[t + 1];
            }
            var mesh = Generated(new Mesh { name = body.name });
            if (n > 65535) mesh.indexFormat = IndexFormat.UInt32;
            mesh.vertices = vertices;
            mesh.uv = flow;
            mesh.uv2 = depth;
            mesh.triangles = tris;
            var normals = new Vector3[n];
            for (int i = 0; i < n; i++) normals[i] = Vector3.up;
            mesh.normals = normals;
            mesh.RecalculateBounds();
            // Waves lift the surface; keep it from being culled at the edges of the view.
            var bounds = mesh.bounds;
            bounds.Expand(new Vector3(4f, 4f, 4f));
            mesh.bounds = bounds;
            return mesh;
        }
    }
}
