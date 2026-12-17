using UnityEngine;
using UnityEngine.Rendering;

namespace TerraForge
{
    /// <summary>
    /// Builds TerraForge's lakes and rivers from water.json, one child object per body, each
    /// drawn with the TerraForge/Water shader. Wind, rain, sky, fog and the clock come from
    /// TerraForgeWeather, so the water reacts to the weather as it does in TerraForge.
    ///
    /// URP setup: turn on Depth Texture and Opaque Texture in the URP asset (the water looks
    /// through itself with them). See docs/WATER.md, "Unity".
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

        void Update() => TerraForgeRipples.Apply();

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
                DestroyImmediate(old.gameObject);
            foreach (var body in file.bodies)
            {
                var go = new GameObject(string.IsNullOrEmpty(body.name) ? "Water" : body.name);
                go.transform.SetParent(transform, false);
                go.AddComponent<MeshFilter>().sharedMesh = BuildMesh(body);
                var mr = go.AddComponent<MeshRenderer>();
                mr.shadowCastingMode = ShadowCastingMode.Off;
                mr.receiveShadows = false;
                if (waterShader != null) mr.sharedMaterial = new Material(waterShader) { name = body.name };
                var b = go.AddComponent<TerraForgeWaterBody>();
                b.look = body.look;
                b.isRiver = body.IsRiver;
                b.id = body.id;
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
            var mesh = new Mesh { name = body.name };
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
