using UnityEngine;

namespace TerraForge
{
    /// <summary>
    /// A starting shape from the TerraForge window's Model page. Its mesh is built from these
    /// settings each time they change (and when the scene opens), so it is never stored in the
    /// scene file. Use Save as a mesh asset on the Model page to keep it as a plain mesh, for
    /// example to edit it with ProBuilder.
    /// </summary>
    [ExecuteAlways]
    [DisallowMultipleComponent]
    [RequireComponent(typeof(MeshFilter), typeof(MeshRenderer))]
    [AddComponentMenu("TerraForge/TerraForge Shape")]
    public class TerraForgeShape : MonoBehaviour
    {
        public ShapeKind kind = ShapeKind.Cube;

        [Header("Size")]
        [Min(0.001f)] public float size = 1f;
        [Min(0.001f)] public float radius = 0.5f;
        [Min(0f)] public float topRadius;
        [Min(0.001f)] public float height = 1f;
        [Min(0.001f)] public float tubeRadius = 0.15f;

        [Header("Detail")]
        [Range(3, 128)] public int sides = 12;
        [Range(3, 128)] public int segments = 16;
        [Range(2, 64)] public int rings = 8;
        [Range(0, 5)] public int subdivisions = 1;
        [Range(3, 64)] public int tubeSegments = 8;
        [Range(1, 128)] public int cutsX = 4;
        [Range(1, 128)] public int cutsZ = 4;
        [Range(3, 128)] public int points = 12;
        public bool filled = true;
        [Tooltip("Smooth shading blends the light across corners. Off shows every face flat.")]
        public bool smoothShading;

        [Header("Modifiers")]
        public bool mirrorX, mirrorY, mirrorZ;
        [Range(1, 50)] public int repeatCount = 1;
        [Tooltip("Each copy moves by the shape's own size times this.")]
        public Vector3 repeatBySize = Vector3.right;
        [Tooltip("Each copy also moves by this many metres.")]
        public Vector3 repeatByMetres = Vector3.zero;
        [Range(0, 4)] public int subdivideLevels;
        public bool subdivideSmooth = true;

        Mesh mesh;

        void OnEnable() => Rebuild();

        void OnValidate()
        {
            // Only refill a mesh already in place: setting MeshFilter.sharedMesh here is not allowed.
            if (mesh != null) Fill();
        }

        void OnDestroy()
        {
            if (mesh == null) return;
            if (Application.isPlaying) Destroy(mesh); else DestroyImmediate(mesh);
            mesh = null;
        }

        /// <summary>Builds the mesh from the settings and puts it on the Mesh Filter.</summary>
        public void Rebuild()
        {
            if (mesh == null)
                mesh = new Mesh { name = "TerraForge " + kind, hideFlags = HideFlags.DontSave };
            Fill();
            var filter = GetComponent<MeshFilter>();
            if (filter != null && filter.sharedMesh != mesh) filter.sharedMesh = mesh;
        }

        void Fill()
        {
            mesh.name = "TerraForge " + kind;
            Build().Fill(mesh, smoothShading);
        }

        /// <summary>The shape with its modifiers, before it becomes a Unity mesh.</summary>
        public ShapeMesh Build()
        {
            ShapeMesh m;
            switch (kind)
            {
                case ShapeKind.Plane: m = ShapeMesh.Grid(size, 1, 1); break;
                case ShapeKind.Grid: m = ShapeMesh.Grid(size, cutsX, cutsZ); break;
                case ShapeKind.Circle: m = ShapeMesh.Circle(radius, points, filled); break;
                case ShapeKind.Cylinder: m = ShapeMesh.Cone(radius, radius, height, sides); break;
                case ShapeKind.Cone: m = ShapeMesh.Cone(radius, topRadius, height, sides); break;
                case ShapeKind.UvSphere: m = ShapeMesh.UvSphere(radius, segments, rings); break;
                case ShapeKind.IcoSphere: m = ShapeMesh.IcoSphere(radius, subdivisions); break;
                case ShapeKind.Torus: m = ShapeMesh.Torus(radius, tubeRadius, segments, tubeSegments); break;
                default: m = ShapeMesh.Cube(size); break;
            }
            m.Subdivide(subdivideLevels, subdivideSmooth);
            if (mirrorX) m.Mirror(0);
            if (mirrorY) m.Mirror(1);
            if (mirrorZ) m.Mirror(2);
            m.Array(repeatCount, repeatBySize, repeatByMetres);
            return m;
        }

        /// <summary>The words TerraForge uses for each shape.</summary>
        public static string Label(ShapeKind k)
        {
            switch (k)
            {
                case ShapeKind.UvSphere: return "Ball (rings)";
                case ShapeKind.IcoSphere: return "Ball (even triangles)";
                case ShapeKind.Torus: return "Ring (torus)";
                default: return k.ToString();
            }
        }

        /// <summary>Settings for a fresh shape, as TerraForge's Add shape list starts them.</summary>
        public void Preset(ShapeKind k)
        {
            kind = k;
            size = k == ShapeKind.Grid ? 2f : 1f;
            radius = 0.5f; topRadius = 0f; height = 1f; tubeRadius = 0.15f;
            sides = 12; segments = 16; rings = 8; subdivisions = 1; tubeSegments = 8;
            cutsX = 4; cutsZ = 4; points = 12; filled = true;
            smoothShading = k != ShapeKind.Cube && k != ShapeKind.Plane && k != ShapeKind.Grid && k != ShapeKind.Circle;
        }
    }
}
