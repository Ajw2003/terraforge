using System;
using System.Collections.Generic;
using UnityEngine;
using UnityEngine.Rendering;

namespace TerraForge
{
    /// <summary>
    /// Draws TerraForge plants (grass, flowers, small bushes) from coverage grids, the way TerraForge does:
    /// many copies of one small mesh, swaying with the wind. Paint them with Window > TerraForge > Plants.
    /// Lives next to TerraForgeScene on the scene root.
    /// </summary>
    [ExecuteAlways]
    [DisallowMultipleComponent]
    [RequireComponent(typeof(TerraForgeScene))]
    [AddComponentMenu("TerraForge/TerraForge Plants")]
    public class TerraForgePlants : MonoBehaviour
    {
        [Tooltip("Size of one coverage cell in metres.")]
        public float cellSize = 1f;
        public int cellsX;
        public int cellsZ;
        public List<PlantKind> kinds = new List<PlantKind>();

        [Tooltip("Plants farther than this from the camera are not drawn. TerraForge draws all of them; lower it if Unity slows down.")]
        public float drawDistance = 400f;

        const int Batch = 1023;
        static readonly int StiffnessId = Shader.PropertyToID("_Stiffness");

        TerraForgeScene scene;
        Material material;
        bool dirty = true;
        readonly List<List<PlantBatch>> batches = new List<List<PlantBatch>>();

        struct PlantBatch
        {
            public Matrix4x4[] matrices;
            public Bounds bounds;
        }

        void OnEnable()
        {
            scene = GetComponent<TerraForgeScene>();
            dirty = true;
            RenderPipelineManager.beginCameraRendering += Draw;
        }

        void OnDisable()
        {
            RenderPipelineManager.beginCameraRendering -= Draw;
            if (material != null)
                DestroyImmediate(material);
            material = null;
        }

        void OnValidate() => dirty = true;

        /// <summary>Call after changing coverage or the ground, so the plants are placed again.</summary>
        public void MarkChanged() => dirty = true;

        public int PlantCount
        {
            get
            {
                if (dirty) Rebuild();
                int n = 0;
                foreach (var list in batches)
                    foreach (var b in list)
                        n += b.matrices.Length;
                return n;
            }
        }

        public float Coverage(int kind, int cx, int cz) =>
            kinds[kind].coverage[cz * cellsX + cx] / 255f;

        void Rebuild()
        {
            dirty = false;
            batches.Clear();
            if (scene == null)
                scene = GetComponent<TerraForgeScene>();
            var spots = new List<PlantSpot>();
            for (int k = 0; k < kinds.Count; k++)
            {
                var kind = kinds[k];
                var list = new List<PlantBatch>();
                batches.Add(list);
                spots.Clear();
                if (kind.coverage == null || kind.coverage.Length != cellsX * cellsZ)
                    continue;
                var info = kind.ToInfo();
                // Walk the grid in 16 x 16 cell blocks so each batch covers a small area (cheap to skip when far).
                for (int bz = 0; bz < cellsZ; bz += 16)
                    for (int bx = 0; bx < cellsX; bx += 16)
                        for (int cz = bz; cz < Mathf.Min(bz + 16, cellsZ); cz++)
                            for (int cx = bx; cx < Mathf.Min(bx + 16, cellsX); cx++)
                            {
                                byte c = kind.coverage[cz * cellsX + cx];
                                if (c != 0)
                                    PlantPlacement.Cell(k, cx, cz, c / 255f, info, cellSize, spots);
                            }

                var current = new List<Matrix4x4>(Mathf.Min(spots.Count, Batch));
                Bounds bounds = new Bounds();
                bool first = true;
                foreach (var s in spots)
                {
                    float y = scene.GroundHeight(s.x, s.z);
                    Vector3 p = TerraForgeSpace.ToUnity(new Vector3(s.x, y, s.z));
                    var m = Matrix4x4.TRS(p, Quaternion.Euler(0f, TerraForgeSpace.YawToUnity(s.yaw), 0f), Vector3.one * s.scale);
                    current.Add(m);
                    if (first) { bounds = new Bounds(p, Vector3.one); first = false; }
                    else bounds.Encapsulate(p);
                    if (current.Count == Batch)
                    {
                        list.Add(MakeBatch(current, bounds));
                        current.Clear();
                        first = true;
                    }
                }
                if (current.Count > 0)
                    list.Add(MakeBatch(current, bounds));
            }
        }

        static PlantBatch MakeBatch(List<Matrix4x4> matrices, Bounds bounds)
        {
            bounds.Expand(4f);
            return new PlantBatch { matrices = matrices.ToArray(), bounds = bounds };
        }

        void Draw(ScriptableRenderContext context, Camera cam)
        {
            if (!isActiveAndEnabled || kinds.Count == 0)
                return;
            if (cam.cameraType == CameraType.Preview || cam.cameraType == CameraType.Reflection)
                return;
            if (dirty)
                Rebuild();
            if (material == null)
            {
                Shader shader = Shader.Find(PlantMaterials.PlantShaderName);
                if (shader == null)
                    return;
                material = new Material(shader) { enableInstancing = true, hideFlags = HideFlags.DontSave };
            }

            for (int k = 0; k < kinds.Count && k < batches.Count; k++)
            {
                var kind = kinds[k];
                Mesh mesh = kind.mesh != null ? kind.mesh : PlaceholderMeshes.For(kind.asset);
                if (mesh == null)
                    continue;
                var props = new MaterialPropertyBlock();
                props.SetFloat(StiffnessId, Mathf.Max(kind.stiffness, 0.05f));
                var rp = new RenderParams(kind.material != null ? kind.material : material)
                {
                    camera = cam,
                    matProps = props,
                    shadowCastingMode = ShadowCastingMode.Off,
                    receiveShadows = false,
                    layer = gameObject.layer,
                };
                Vector3 camPos = cam.transform.position;
                float far2 = drawDistance * drawDistance;
                foreach (var batch in batches[k])
                {
                    if (batch.bounds.SqrDistance(camPos) > far2)
                        continue;
                    rp.worldBounds = batch.bounds;
                    Graphics.RenderMeshInstanced(rp, mesh, 0, batch.matrices);
                }
            }
        }
    }

    [Serializable]
    public class PlantKind
    {
        [Tooltip("Which plant from the drawer this is.")]
        public string asset = "";
        [Tooltip("Plants in a fully covered cell.")]
        public float perCell = 4f;
        [Tooltip("Smallest size, as a multiple of the plant's own size.")]
        public float minScale = 0.8f;
        [Tooltip("Largest size, as a multiple of the plant's own size.")]
        public float maxScale = 1.2f;
        [Tooltip("How much the plant resists the wind. 2 bends half as much as 1.")]
        public float stiffness = 1f;
        [Tooltip("Mesh to draw. Empty = a simple built-in stand-in.")]
        public Mesh mesh;
        [Tooltip("Material to draw with. Empty = the TerraForge plant look.")]
        public Material material;
        [HideInInspector] public string file = "";
        [HideInInspector] public byte[] coverage = new byte[0];

        public PlantKindInfo ToInfo() => new PlantKindInfo
        {
            asset = asset,
            coverage = file,
            per_cell = perCell,
            min_scale = minScale,
            max_scale = maxScale,
            stiffness = stiffness,
        };
    }

    public static class PlantMaterials
    {
        public const string PlantShaderName = "TerraForge/Plants";
        public const string GroundShaderName = "TerraForge/Ground";
    }
}
