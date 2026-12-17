using System;
using System.Collections.Generic;
using UnityEngine;

namespace TerraForge
{
    /// <summary>
    /// The root of a TerraForge scene inside Unity. Made by the importer (Window > TerraForge).
    /// It keeps the data Unity edits and writes back: ground paint layers, plant coverage, and
    /// where the bundle folder is. Objects are child GameObjects with a TerraForgeObject on them.
    /// </summary>
    [ExecuteAlways]
    [DisallowMultipleComponent]
    [AddComponentMenu("TerraForge/TerraForge Scene")]
    public class TerraForgeScene : MonoBehaviour
    {
        [Tooltip("The TerraForge export folder this scene came from. Save back writes here.")]
        public string bundleFolder = "";

        [Tooltip("The scene's name in TerraForge.")]
        public string sceneName = "";

        public Terrain terrain;
        public Transform objectsParent;

        [Header("Terrain as TerraForge sees it")]
        public int pointsX;
        public int pointsZ;
        public float spacing = 1f;

        [Tooltip("Ground paint layers in TerraForge's order.")]
        public List<GroundLayer> layers = new List<GroundLayer>();

        [Tooltip("Baked ground colour, used only when there are no layers (Unity texture orientation).")]
        public Texture2D bakedGroundColor;

        public List<AssetInfo> assets = new List<AssetInfo>();

        [Tooltip("TerraForge node-graph materials, by asset id. Objects of that asset use it, also new ones from the brush.")]
        public List<AssetMaterial> materials = new List<AssetMaterial>();

        [Tooltip("The largest object id read or made so far. New objects get the next one.")]
        public long lastObjectId;

        public const string GroundColorProperty = "_GroundColor";

        Texture2D groundTexture;

        void OnEnable() => RefreshGroundColor();

        void OnDisable()
        {
            if (groundTexture != null)
                DestroyImmediate(groundTexture);
            groundTexture = null;
        }

        /// <summary>The TerraForge material chosen for an asset, or null.</summary>
        public Material MaterialFor(string assetId)
        {
            foreach (var m in materials)
                if (m.asset == assetId && m.material != null)
                    return m.material;
            return null;
        }

        // ---------- TerraForge-space lookups ----------

        public Vector3 TerrainOriginUnity => terrain != null ? terrain.transform.position : Vector3.zero;

        /// <summary>Ground height in metres at TerraForge (x, z).</summary>
        public float GroundHeight(float tfX, float tfZ)
        {
            if (terrain == null)
                return 0f;
            Vector3 u = TerraForgeSpace.ToUnity(new Vector3(tfX, 0f, tfZ));
            return terrain.SampleHeight(u) + terrain.transform.position.y;
        }

        /// <summary>Ground normal at TerraForge (x, z), in TerraForge space.</summary>
        public Vector3 GroundNormal(float tfX, float tfZ)
        {
            if (terrain == null || terrain.terrainData == null)
                return Vector3.up;
            Vector3 u = TerraForgeSpace.ToUnity(new Vector3(tfX, 0f, tfZ)) - terrain.transform.position;
            Vector3 size = terrain.terrainData.size;
            Vector3 n = terrain.terrainData.GetInterpolatedNormal(u.x / size.x, u.z / size.z);
            return TerraForgeSpace.FromUnity(n);
        }

        public bool ContainsTF(float tfX, float tfZ) =>
            tfX >= 0f && tfZ >= 0f && tfX <= (pointsX - 1) * spacing && tfZ <= (pointsZ - 1) * spacing;

        // ---------- Ground paint ----------

        /// <summary>Linear ground colour at heightmap point (i, k) in TerraForge order.</summary>
        public Color GroundColorAt(int i, int k)
        {
            if (layers.Count == 0)
                return new Color(0.35f, 0.42f, 0.25f);
            int at = k * pointsX + i;
            float r = 0, g = 0, b = 0, sum = 0;
            foreach (var layer in layers)
            {
                if (layer.weights == null || at >= layer.weights.Length)
                    continue;
                float w = layer.weights[at];
                r += w * layer.color.r; g += w * layer.color.g; b += w * layer.color.b; sum += w;
            }
            if (sum <= 0f)
                return layers[0].color;
            return new Color(r / sum, g / sum, b / sum, 1f);
        }

        /// <summary>Rebuilds the ground colour texture from the layers and hands it to the terrain material.</summary>
        public void RefreshGroundColor()
        {
            if (terrain == null || pointsX < 2 || pointsZ < 2)
                return;
            Texture2D tex = bakedGroundColor;
            if (layers.Count > 0)
            {
                if (groundTexture == null || groundTexture.width != pointsX || groundTexture.height != pointsZ)
                {
                    if (groundTexture != null)
                        DestroyImmediate(groundTexture);
                    // Linear texture: the colours are linear, and the shader uses them as they are.
                    groundTexture = new Texture2D(pointsX, pointsZ, TextureFormat.RGBA32, false, true)
                    {
                        name = "TerraForge ground colour",
                        wrapMode = TextureWrapMode.Clamp,
                        filterMode = FilterMode.Bilinear,
                        hideFlags = HideFlags.DontSave,
                    };
                }
                var pixels = new Color32[pointsX * pointsZ];
                for (int k = 0; k < pointsZ; k++)
                    for (int i = 0; i < pointsX; i++)
                    {
                        // Unity column = reversed TerraForge column (Unity x = -TerraForge x).
                        pixels[k * pointsX + (pointsX - 1 - i)] = GroundColorAt(i, k);
                    }
                groundTexture.SetPixels32(pixels);
                groundTexture.Apply(false);
                tex = groundTexture;
            }
            if (terrain.materialTemplate != null && tex != null && terrain.materialTemplate.HasProperty(GroundColorProperty))
                terrain.materialTemplate.SetTexture(GroundColorProperty, tex);
        }

        // ---------- Objects ----------

        public long NextObjectId() => ++lastObjectId;

        public AssetInfo FindAsset(string id) => assets.Find(a => a.id == id);
    }

    [Serializable]
    public class GroundLayer
    {
        public string name = "";
        [Tooltip("Linear colour of this layer.")]
        public Color color = Color.gray;
        [HideInInspector] public string file = "";
        [HideInInspector] public byte[] weights = new byte[0];
    }

    [Serializable]
    public class AssetMaterial
    {
        public string asset = "";
        public Material material;
    }
}
