using System.Collections.Generic;
using UnityEngine;

namespace TerraForge
{
    /// <summary>
    /// Simple low-poly stand-ins, used when an export has no mesh file for an asset (or glTF import
    /// is not installed). Picked by words in the asset id: tree, pine, grass, flower, fern, bush, rock, boulder,
    /// stump, marker. Vertex colours are linear, like TerraForge's.
    /// </summary>
    public static class PlaceholderMeshes
    {
        static readonly Dictionary<string, Mesh> Cache = new Dictionary<string, Mesh>();

        public static Mesh For(string assetId)
        {
            string id = (assetId ?? "").ToLowerInvariant();
            if (Cache.TryGetValue(id, out Mesh cached) && cached != null)
                return cached;
            var b = new Builder();
            if (id.Contains("marker"))
                b.Box(new Vector3(0f, 10f, 0f), new Vector3(1f, 20f, 1f), new Color(0.8f, 0.1f, 0.1f));
            else if (id.Contains("pine"))
            {
                b.Cone(0f, 1.2f, 0.25f, 6, new Color(0.18f, 0.10f, 0.05f));
                b.Cone(1.0f, 4.0f, 1.4f, 7, new Color(0.05f, 0.18f, 0.07f));
                b.Cone(2.6f, 5.4f, 0.9f, 7, new Color(0.06f, 0.22f, 0.08f));
            }
            else if (id.Contains("tree"))
            {
                b.Cone(0f, 2.0f, 0.25f, 6, new Color(0.18f, 0.10f, 0.05f));
                b.Blob(new Vector3(0f, 3.0f, 0f), 1.6f, new Color(0.10f, 0.25f, 0.06f));
            }
            else if (id.Contains("grass") || id.Contains("flower") || id.Contains("fern"))
                b.Grass(id.Contains("flower") ? new Color(0.6f, 0.45f, 0.08f)
                    : id.Contains("fern") ? new Color(0.07f, 0.24f, 0.05f)
                    : new Color(0.12f, 0.30f, 0.06f));
            else if (id.Contains("bush"))
                b.Blob(new Vector3(0f, 0.5f, 0f), 0.7f, new Color(0.09f, 0.22f, 0.06f));
            else if (id.Contains("stump"))
                b.Cone(0f, 0.5f, 0.35f, 7, new Color(0.20f, 0.12f, 0.06f), 0.3f);
            else if (id.Contains("boulder"))
                b.Blob(new Vector3(0f, 0.6f, 0f), 1.2f, new Color(0.25f, 0.25f, 0.24f));
            else if (id.Contains("rock"))
                b.Blob(new Vector3(0f, 0.2f, 0f), 0.4f, new Color(0.30f, 0.29f, 0.27f));
            else
                b.Box(new Vector3(0f, 0.5f, 0f), Vector3.one, new Color(0.5f, 0.5f, 0.5f));
            Mesh mesh = b.ToMesh("TerraForge stand-in: " + (string.IsNullOrEmpty(id) ? "object" : id));
            Cache[id] = mesh;
            return mesh;
        }

        class Builder
        {
            readonly List<Vector3> v = new List<Vector3>();
            readonly List<Vector3> n = new List<Vector3>();
            readonly List<Color> c = new List<Color>();
            readonly List<int> t = new List<int>();

            // Point inside the shape being built; triangles are turned to face away from it.
            Vector3 inside;
            bool orient;

            // Flat-shaded triangle: each triangle gets its own vertices, the low-poly look.
            void Tri(Vector3 a, Vector3 b2, Vector3 d, Color col)
            {
                Vector3 nn = Vector3.Cross(b2 - a, d - a).normalized;
                if (orient && Vector3.Dot(nn, (a + b2 + d) / 3f - inside) < 0f)
                {
                    (b2, d) = (d, b2); // Unity's front faces wind clockwise
                    nn = -nn;
                }
                int i = v.Count;
                v.Add(a); v.Add(b2); v.Add(d);
                n.Add(nn); n.Add(nn); n.Add(nn);
                c.Add(col); c.Add(col); c.Add(col);
                t.Add(i); t.Add(i + 1); t.Add(i + 2);
            }

            public void Cone(float y0, float y1, float r, int sides, Color col, float topRadius = 0f)
            {
                inside = new Vector3(0f, (y0 + y1) * 0.5f, 0f);
                orient = true;
                for (int s = 0; s < sides; s++)
                {
                    float a0 = s * Mathf.PI * 2f / sides, a1 = (s + 1) * Mathf.PI * 2f / sides;
                    Vector3 p0 = new Vector3(Mathf.Sin(a0) * r, y0, Mathf.Cos(a0) * r);
                    Vector3 p1 = new Vector3(Mathf.Sin(a1) * r, y0, Mathf.Cos(a1) * r);
                    Vector3 q0 = new Vector3(Mathf.Sin(a0) * topRadius, y1, Mathf.Cos(a0) * topRadius);
                    Vector3 q1 = new Vector3(Mathf.Sin(a1) * topRadius, y1, Mathf.Cos(a1) * topRadius);
                    Tri(p0, q0, p1, col);
                    if (topRadius > 0f)
                    {
                        Tri(p1, q0, q1, col);
                        Tri(q0, new Vector3(0f, y1, 0f), q1, col);
                    }
                }
            }

            public void Blob(Vector3 centre, float r, Color col)
            {
                inside = centre;
                orient = true;
                // A squashed octahedron split once: reads as a low-poly rock or leaf ball.
                Vector3[] p =
                {
                    new Vector3(0, 1, 0), new Vector3(1, 0, 0), new Vector3(0, 0, 1),
                    new Vector3(-1, 0, 0), new Vector3(0, 0, -1), new Vector3(0, -0.6f, 0),
                };
                int[] f = { 0, 2, 1, 0, 3, 2, 0, 4, 3, 0, 1, 4, 5, 1, 2, 5, 2, 3, 5, 3, 4, 5, 4, 1 };
                for (int i = 0; i < f.Length; i += 3)
                {
                    Vector3 a = p[f[i]], b2 = p[f[i + 1]], d = p[f[i + 2]];
                    Vector3 ab = ((a + b2) * 0.5f).normalized, bd = ((b2 + d) * 0.5f).normalized, da = ((d + a) * 0.5f).normalized;
                    Vector3 S(Vector3 q) => centre + new Vector3(q.x * r, q.y * r * 0.8f, q.z * r);
                    Tri(S(a), S(ab), S(da), col);
                    Tri(S(ab), S(b2), S(bd), col);
                    Tri(S(da), S(bd), S(d), col);
                    Tri(S(ab), S(bd), S(da), col * 0.92f);
                }
            }

            public void Box(Vector3 centre, Vector3 size, Color col)
            {
                Vector3 h = size * 0.5f;
                inside = centre;
                orient = true;
                Vector3 P(float x, float y, float z) => centre + new Vector3(x * h.x, y * h.y, z * h.z);
                void Quad(Vector3 a, Vector3 b2, Vector3 d, Vector3 e) { Tri(a, b2, d, col); Tri(a, d, e, col); }
                Quad(P(-1, -1, 1), P(-1, 1, 1), P(1, 1, 1), P(1, -1, 1));
                Quad(P(1, -1, -1), P(1, 1, -1), P(-1, 1, -1), P(-1, -1, -1));
                Quad(P(1, -1, 1), P(1, 1, 1), P(1, 1, -1), P(1, -1, -1));
                Quad(P(-1, -1, -1), P(-1, 1, -1), P(-1, 1, 1), P(-1, -1, 1));
                Quad(P(-1, 1, 1), P(-1, 1, -1), P(1, 1, -1), P(1, 1, 1));
            }

            public void Grass(Color col)
            {
                // Three crossed blades, 0.5 m tall. Drawn two-sided by the plant shader.
                orient = false;
                for (int i = 0; i < 3; i++)
                {
                    float a = i * Mathf.PI / 3f;
                    Vector3 side = new Vector3(Mathf.Cos(a), 0f, Mathf.Sin(a)) * 0.12f;
                    Vector3 lean = new Vector3(Mathf.Sin(a), 0f, -Mathf.Cos(a)) * 0.08f;
                    Tri(-side, new Vector3(0f, 0.5f, 0f) + lean, side, col);
                }
            }

            public Mesh ToMesh(string name)
            {
                var m = new Mesh { name = name, hideFlags = HideFlags.DontSave };
                m.SetVertices(v);
                m.SetNormals(n);
                m.SetColors(c);
                m.SetTriangles(t, 0);
                m.RecalculateBounds();
                return m;
            }
        }
    }
}
