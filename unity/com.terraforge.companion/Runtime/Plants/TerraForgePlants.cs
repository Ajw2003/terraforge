using System;
using System.Collections.Generic;
using UnityEngine;
using UnityEngine.Rendering;

namespace TerraForge
{
    /// <summary>
    /// Draws TerraForge plants (grass, flowers, ferns, bushes, trees) from coverage grids, the way TerraForge does:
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
        [Tooltip("How far each plant's root sits below the ground, in metres.")]
        public float sink = 0.03f;
        public List<PlantKind> kinds = new List<PlantKind>();

        [Tooltip("Plants farther than this from the camera are not drawn. 0 = draw all of them, like TerraForge. Small plants also fade with their own fade distance.")]
        public float drawDistance;

        const int Batch = 1023;
        const int Block = 16; // slots per side in one batch area
        static readonly int StiffnessId = Shader.PropertyToID("_Stiffness");
        static readonly int FadeId = Shader.PropertyToID("_FadeDistance");
        static readonly int HeightId = Shader.PropertyToID("_PlantHeight");
        static readonly int PlantDataId = Shader.PropertyToID("_PlantData");

        TerraForgeScene scene;
        Material material;
        bool dirty = true;
        readonly List<List<PlantBatch>> batches = new List<List<PlantBatch>>();

        struct PlantBatch
        {
            public Matrix4x4[] matrices;
            public Vector4[] data; // x: phase, y: shade
            public Bounds bounds;
            public MaterialPropertyBlock props;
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

        /// <summary>Works out every plant from coverage with TerraForge's rule (export-notes.md, "Plants (foliage) in Unity", section 3).</summary>
        void Rebuild()
        {
            dirty = false;
            batches.Clear();
            if (scene == null)
                scene = GetComponent<TerraForgeScene>();
            float sizeX = (scene.pointsX - 1) * scene.spacing;
            float sizeZ = (scene.pointsZ - 1) * scene.spacing;
            var spots = new List<PlantSpot>();
            var matrices = new List<Matrix4x4>(Batch);
            var data = new List<Vector4>(Batch);
            for (int n = 0; n < kinds.Count; n++)
            {
                var kind = kinds[n];
                var list = new List<PlantBatch>();
                batches.Add(list);
                if (kind.coverage == null || kind.coverage.Length != cellsX * cellsZ || sizeX <= 0f || sizeZ <= 0f)
                    continue;
                var info = kind.ToInfo();
                if (info.slot <= 0f)
                    continue;
                int k = PlantKindTable.Index(kind.asset, n);
                int slotsX = PlantPlacement.SlotCount(sizeX, info.slot);
                int slotsZ = PlantPlacement.SlotCount(sizeZ, info.slot);

                // Walk the slots in blocks so each batch covers a small area (cheap to skip when far).
                for (int bz = 0; bz < slotsZ; bz += Block)
                    for (int bx = 0; bx < slotsX; bx += Block)
                    {
                        spots.Clear();
                        for (int sz = bz; sz < Mathf.Min(bz + Block, slotsZ); sz++)
                        {
                            int cz = PlantPlacement.CellOf(sz, info.slot, cellSize);
                            if (cz < 0 || cz >= cellsZ) continue;
                            for (int sx = bx; sx < Mathf.Min(bx + Block, slotsX); sx++)
                            {
                                int cx = PlantPlacement.CellOf(sx, info.slot, cellSize);
                                if (cx < 0 || cx >= cellsX) continue;
                                PlantPlacement.Slot(k, sx, sz, kind.coverage[cz * cellsX + cx], info, sizeX, sizeZ, spots);
                            }
                        }
                        AddBatches(list, spots, matrices, data);
                    }
            }
        }

        void AddBatches(List<PlantBatch> list, List<PlantSpot> spots, List<Matrix4x4> matrices, List<Vector4> data)
        {
            matrices.Clear();
            data.Clear();
            Bounds bounds = new Bounds();
            foreach (var s in spots)
            {
                float y = scene.GroundHeight(s.x, s.z) - sink;
                Vector3 p = TerraForgeSpace.ToUnity(new Vector3(s.x, y, s.z));
                // TerraForge turns a plant mesh by (x cos - z sin, x sin + z cos). With the left/right flip
                // that is a turn of +yaw about Unity's Y (the opposite sign from objects, which use glam's turn).
                var m = Matrix4x4.TRS(p, Quaternion.Euler(0f, s.yaw * Mathf.Rad2Deg, 0f), Vector3.one * s.scale);
                if (matrices.Count == 0) bounds = new Bounds(p, Vector3.one);
                else bounds.Encapsulate(p);
                matrices.Add(m);
                data.Add(new Vector4(s.phase, s.shade, 0f, 0f));
                if (matrices.Count == Batch)
                {
                    list.Add(MakeBatch(matrices, data, bounds));
                    matrices.Clear();
                    data.Clear();
                }
            }
            if (matrices.Count > 0)
                list.Add(MakeBatch(matrices, data, bounds));
        }

        static PlantBatch MakeBatch(List<Matrix4x4> matrices, List<Vector4> data, Bounds bounds)
        {
            bounds.Expand(12f); // room for the plant's own height and its sway
            var b = new PlantBatch { matrices = matrices.ToArray(), data = data.ToArray(), bounds = bounds, props = new MaterialPropertyBlock() };
            b.props.SetVectorArray(PlantDataId, b.data);
            return b;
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

            Vector3 camPos = cam.transform.position;
            for (int n = 0; n < kinds.Count && n < batches.Count; n++)
            {
                var kind = kinds[n];
                Mesh mesh = kind.mesh != null ? kind.mesh : PlaceholderMeshes.For(kind.asset);
                if (mesh == null)
                    continue;
                float fade = Mathf.Max(kind.fadeDistance, 0f);
                float far = fade > 0f ? fade : float.MaxValue;
                if (drawDistance > 0f) far = Mathf.Min(far, drawDistance);
                float far2 = far >= float.MaxValue ? float.MaxValue : far * far;
                var rp = new RenderParams(kind.material != null ? kind.material : material)
                {
                    camera = cam,
                    shadowCastingMode = ShadowCastingMode.Off,
                    receiveShadows = false,
                    layer = gameObject.layer,
                };
                foreach (var batch in batches[n])
                {
                    if (batch.bounds.SqrDistance(camPos) > far2)
                        continue;
                    batch.props.SetFloat(StiffnessId, Mathf.Max(kind.stiffness, 0.1f));
                    batch.props.SetFloat(FadeId, fade);
                    batch.props.SetFloat(HeightId, Mathf.Max(mesh.bounds.max.y, 0.01f));
                    rp.matProps = batch.props;
                    rp.worldBounds = batch.bounds;
                    Graphics.RenderMeshInstanced(rp, mesh, 0, batch.matrices);
                }
            }
        }
    }

    [Serializable]
    public class PlantKind
    {
        [Tooltip("Which TerraForge plant kind this is (short_grass, tall_grass, wildflowers, fern, bush, pine_tree, leafy_tree).")]
        public string asset = "";
        [Tooltip("Slot size in metres. Each slot holds up to 'Plants per slot' plants.")]
        public float slot = 1f;
        [Tooltip("Plants in a fully covered slot.")]
        public float perSlot = 3f;
        [Tooltip("How far a plant may wander inside its slot: 0 = in the middle, 1 = anywhere.")]
        public float jitter = 1f;
        [Tooltip("Smallest size, as a multiple of the plant's own size.")]
        public float minScale = 0.75f;
        [Tooltip("Largest size, as a multiple of the plant's own size.")]
        public float maxScale = 1.3f;
        [Tooltip("Wind speed in m/s at which the top leans half of its furthest. Higher = stiffer.")]
        public float stiffness = 6f;
        [Tooltip("Plants shrink away near this distance from the camera, in metres. 0 = never.")]
        public float fadeDistance = 110f;
        [Tooltip("Mesh to draw. Empty = a simple built-in stand-in.")]
        public Mesh mesh;
        [Tooltip("Material to draw with. Empty = the TerraForge plant look.")]
        public Material material;
        [HideInInspector] public string file = "";
        [HideInInspector] public byte[] coverage = new byte[0];

        public static PlantKind From(PlantKindInfo info)
        {
            var d = info.WithDefaults();
            return new PlantKind
            {
                asset = d.asset,
                file = d.coverage,
                slot = d.slot,
                perSlot = d.per_slot,
                jitter = d.jitter,
                minScale = d.min_scale,
                maxScale = d.max_scale,
                stiffness = d.stiffness,
                fadeDistance = d.fade_distance,
            };
        }

        public PlantKindInfo ToInfo() => new PlantKindInfo
        {
            asset = asset,
            coverage = file,
            slot = slot,
            per_slot = perSlot,
            jitter = jitter,
            min_scale = minScale,
            max_scale = maxScale,
            stiffness = stiffness,
            fade_distance = fadeDistance,
        };
    }

    public static class PlantMaterials
    {
        public const string PlantShaderName = "TerraForge/Plants";
        public const string GroundShaderName = "TerraForge/Ground";
    }
}
