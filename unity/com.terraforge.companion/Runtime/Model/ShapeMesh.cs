using System.Collections.Generic;
using UnityEngine;
using UnityEngine.Rendering;

namespace TerraForge
{
    /// <summary>The starting shapes of TerraForge's Add shape list (tf_model's primitives).</summary>
    public enum ShapeKind { Cube, Plane, Cylinder, UvSphere, IcoSphere, Cone, Torus, Circle, Grid }

    /// <summary>
    /// Builds TerraForge's starting shapes as Unity meshes, centred on the origin, in metres, facing
    /// outwards, with tidy UVs, plus the modifiers the Model page offers (mirror, repeat in a row,
    /// smooth by subdividing). Unity is left-handed, so triangles wind clockwise seen from outside.
    /// </summary>
    public class ShapeMesh
    {
        public readonly List<Vector3> v = new List<Vector3>();
        public readonly List<Vector3> n = new List<Vector3>();
        public readonly List<Vector2> uv = new List<Vector2>();
        public readonly List<int> t = new List<int>();

        int Add(Vector3 p, Vector3 normal, Vector2 tex)
        {
            v.Add(p); n.Add(normal); uv.Add(tex);
            return v.Count - 1;
        }

        /// <summary>A triangle seen from outside with corners a, b, c going round anticlockwise (TerraForge's order).</summary>
        void Tri(int a, int b, int c) { t.Add(a); t.Add(c); t.Add(b); }

        void Quad(int a, int b, int c, int d) { Tri(a, b, c); Tri(a, c, d); }

        // ---------- shapes ----------

        public static ShapeMesh Cube(float size)
        {
            var m = new ShapeMesh();
            float h = size * 0.5f;
            void Side(Vector3 normal, Vector3 right, Vector3 up, Vector2 cell)
            {
                Vector3 c = normal * h;
                // UV cross: each side a quarter-by-third cell.
                Vector2 o = new Vector2(cell.x / 4f, cell.y / 3f), s = new Vector2(0.25f, 1f / 3f);
                int a = m.Add(c - right * h - up * h, normal, o);
                int b = m.Add(c + right * h - up * h, normal, o + new Vector2(s.x, 0));
                int d = m.Add(c + right * h + up * h, normal, o + s);
                int e = m.Add(c - right * h + up * h, normal, o + new Vector2(0, s.y));
                m.Quad(a, b, d, e);
            }
            Side(Vector3.forward, Vector3.left, Vector3.up, new Vector2(1, 1));
            Side(Vector3.back, Vector3.right, Vector3.up, new Vector2(3, 1));
            Side(Vector3.right, Vector3.forward, Vector3.up, new Vector2(0, 1));
            Side(Vector3.left, Vector3.back, Vector3.up, new Vector2(2, 1));
            Side(Vector3.up, Vector3.right, Vector3.forward, new Vector2(1, 2));
            Side(Vector3.down, Vector3.right, Vector3.back, new Vector2(1, 0));
            return m;
        }

        public static ShapeMesh Grid(float size, int cutsX, int cutsZ)
        {
            var m = new ShapeMesh();
            cutsX = Mathf.Max(1, cutsX); cutsZ = Mathf.Max(1, cutsZ);
            for (int k = 0; k <= cutsZ; k++)
                for (int i = 0; i <= cutsX; i++)
                {
                    float u = i / (float)cutsX, w = k / (float)cutsZ;
                    m.Add(new Vector3((u - 0.5f) * size, 0f, (w - 0.5f) * size), Vector3.up, new Vector2(u, w));
                }
            int row = cutsX + 1;
            for (int k = 0; k < cutsZ; k++)
                for (int i = 0; i < cutsX; i++)
                {
                    int a = k * row + i;
                    // Seen from above (+Y), x right and z away: a, a+1, a+row+1, a+row is clockwise in Unity.
                    m.t.Add(a); m.t.Add(a + row); m.t.Add(a + row + 1);
                    m.t.Add(a); m.t.Add(a + row + 1); m.t.Add(a + 1);
                }
            return m;
        }

        public static ShapeMesh Circle(float radius, int points, bool filled)
        {
            var m = new ShapeMesh();
            points = Mathf.Max(3, points);
            int centre = m.Add(Vector3.zero, Vector3.up, new Vector2(0.5f, 0.5f));
            for (int i = 0; i < points; i++)
            {
                float a = i * Mathf.PI * 2f / points;
                Vector2 d = new Vector2(Mathf.Cos(a), Mathf.Sin(a));
                m.Add(new Vector3(d.x * radius, 0f, d.y * radius), Vector3.up, d * 0.5f + new Vector2(0.5f, 0.5f));
            }
            if (filled)
                for (int i = 0; i < points; i++)
                {
                    int a = 1 + i, b = 1 + (i + 1) % points;
                    m.t.Add(centre); m.t.Add(b); m.t.Add(a);
                }
            return m;
        }

        /// <summary>A cylinder when the two radii match, a cone when the top radius is 0.</summary>
        public static ShapeMesh Cone(float radius, float topRadius, float height, int sides)
        {
            var m = new ShapeMesh();
            sides = Mathf.Max(3, sides);
            float y0 = -height * 0.5f, y1 = height * 0.5f;
            float slope = (radius - topRadius) / Mathf.Max(height, 1e-5f);
            // Side wall: one column of quads, shared normals so it looks round.
            for (int i = 0; i <= sides; i++)
            {
                float a = i * Mathf.PI * 2f / sides;
                Vector3 d = new Vector3(Mathf.Cos(a), 0f, Mathf.Sin(a));
                Vector3 normal = (d + Vector3.up * slope).normalized;
                float u = i / (float)sides;
                m.Add(d * radius + Vector3.up * y0, normal, new Vector2(u, 0f));
                m.Add(d * topRadius + Vector3.up * y1, normal, new Vector2(u, 0.5f));
            }
            for (int i = 0; i < sides; i++)
            {
                int a = i * 2, b = a + 2;
                // Outward, going round with +angle (x towards z) is clockwise seen from outside in Unity.
                m.t.Add(a); m.t.Add(a + 1); m.t.Add(b + 1);
                m.t.Add(a); m.t.Add(b + 1); m.t.Add(b);
            }
            void Cap(float y, float r, bool top)
            {
                if (r <= 1e-5f) return;
                Vector3 normal = top ? Vector3.up : Vector3.down;
                Vector2 off = new Vector2(top ? 0.25f : 0.75f, 0.75f);
                int centre = m.Add(new Vector3(0, y, 0), normal, off);
                int first = m.v.Count;
                for (int i = 0; i < sides; i++)
                {
                    float a = i * Mathf.PI * 2f / sides;
                    Vector2 d = new Vector2(Mathf.Cos(a), Mathf.Sin(a));
                    m.Add(new Vector3(d.x * r, y, d.y * r), normal, off + d * 0.24f);
                }
                for (int i = 0; i < sides; i++)
                {
                    int a = first + i, b = first + (i + 1) % sides;
                    if (top) { m.t.Add(centre); m.t.Add(b); m.t.Add(a); }
                    else { m.t.Add(centre); m.t.Add(a); m.t.Add(b); }
                }
            }
            Cap(y1, topRadius, true);
            Cap(y0, radius, false);
            return m;
        }

        public static ShapeMesh UvSphere(float radius, int segments, int rings)
        {
            var m = new ShapeMesh();
            segments = Mathf.Max(3, segments); rings = Mathf.Max(2, rings);
            for (int r = 0; r <= rings; r++)
            {
                float phi = Mathf.PI * r / rings; // 0 at the top
                for (int s = 0; s <= segments; s++)
                {
                    float th = Mathf.PI * 2f * s / segments;
                    Vector3 d = new Vector3(Mathf.Sin(phi) * Mathf.Cos(th), Mathf.Cos(phi), Mathf.Sin(phi) * Mathf.Sin(th));
                    m.Add(d * radius, d, new Vector2(s / (float)segments, 1f - r / (float)rings));
                }
            }
            int row = segments + 1;
            for (int r = 0; r < rings; r++)
                for (int s = 0; s < segments; s++)
                {
                    int a = r * row + s, b = a + 1, c = a + row, d = c + 1;
                    if (r != 0) { m.t.Add(a); m.t.Add(b); m.t.Add(d); }
                    if (r != rings - 1) { m.t.Add(a); m.t.Add(d); m.t.Add(c); }
                }
            return m;
        }

        public static ShapeMesh IcoSphere(float radius, int subdivisions)
        {
            float g = (1f + Mathf.Sqrt(5f)) * 0.5f;
            var pts = new List<Vector3>
            {
                new Vector3(-1, g, 0), new Vector3(1, g, 0), new Vector3(-1, -g, 0), new Vector3(1, -g, 0),
                new Vector3(0, -1, g), new Vector3(0, 1, g), new Vector3(0, -1, -g), new Vector3(0, 1, -g),
                new Vector3(g, 0, -1), new Vector3(g, 0, 1), new Vector3(-g, 0, -1), new Vector3(-g, 0, 1),
            };
            for (int i = 0; i < pts.Count; i++) pts[i] = pts[i].normalized;
            var faces = new List<int>
            {
                0, 11, 5, 0, 5, 1, 0, 1, 7, 0, 7, 10, 0, 10, 11, 1, 5, 9, 5, 11, 4, 11, 10, 2, 10, 7, 6, 7, 1, 8,
                3, 9, 4, 3, 4, 2, 3, 2, 6, 3, 6, 8, 3, 8, 9, 4, 9, 5, 2, 4, 11, 6, 2, 10, 8, 6, 7, 9, 8, 1,
            };
            for (int level = 0; level < Mathf.Clamp(subdivisions, 0, 5); level++)
            {
                var mid = new Dictionary<long, int>();
                int Mid(int a, int b)
                {
                    long key = a < b ? ((long)a << 32) | (uint)b : ((long)b << 32) | (uint)a;
                    if (mid.TryGetValue(key, out int at)) return at;
                    pts.Add(((pts[a] + pts[b]) * 0.5f).normalized);
                    mid[key] = pts.Count - 1;
                    return pts.Count - 1;
                }
                var next = new List<int>(faces.Count * 4);
                for (int f = 0; f < faces.Count; f += 3)
                {
                    int a = faces[f], b = faces[f + 1], c = faces[f + 2];
                    int ab = Mid(a, b), bc = Mid(b, c), ca = Mid(c, a);
                    next.AddRange(new[] { a, ab, ca, b, bc, ab, c, ca, bc, ab, bc, ca });
                }
                faces = next;
            }
            var m = new ShapeMesh();
            foreach (var p in pts)
                m.Add(p * radius, p, new Vector2(0.5f + Mathf.Atan2(p.z, p.x) / (2f * Mathf.PI), 0.5f + Mathf.Asin(Mathf.Clamp(p.y, -1f, 1f)) / Mathf.PI));
            // The table above goes round anticlockwise in a right-handed frame; with Unity's left
            // hand the same order is clockwise from outside, so it is used as it is.
            m.t.AddRange(faces);
            return m;
        }

        public static ShapeMesh Torus(float radius, float tube, int segments, int tubeSegments)
        {
            var m = new ShapeMesh();
            segments = Mathf.Max(3, segments); tubeSegments = Mathf.Max(3, tubeSegments);
            for (int s = 0; s <= segments; s++)
            {
                float a = Mathf.PI * 2f * s / segments;
                Vector3 dir = new Vector3(Mathf.Cos(a), 0f, Mathf.Sin(a));
                for (int k = 0; k <= tubeSegments; k++)
                {
                    float b = Mathf.PI * 2f * k / tubeSegments;
                    Vector3 normal = dir * Mathf.Cos(b) + Vector3.up * Mathf.Sin(b);
                    m.Add(dir * radius + normal * tube, normal, new Vector2(s / (float)segments, k / (float)tubeSegments));
                }
            }
            int row = tubeSegments + 1;
            for (int s = 0; s < segments; s++)
                for (int k = 0; k < tubeSegments; k++)
                {
                    int a = s * row + k, b = a + row, c = b + 1, d = a + 1;
                    m.t.Add(a); m.t.Add(d); m.t.Add(c);
                    m.t.Add(a); m.t.Add(c); m.t.Add(b);
                }
            return m;
        }

        // ---------- modifiers ----------

        /// <summary>Adds a copy reflected across the shape's centre on one axis (0 x, 1 y, 2 z).</summary>
        public void Mirror(int axis)
        {
            int count = v.Count, tris = t.Count;
            for (int i = 0; i < count; i++)
            {
                Vector3 p = v[i], q = n[i];
                p[axis] = -p[axis]; q[axis] = -q[axis];
                v.Add(p); n.Add(q); uv.Add(new Vector2(1f - uv[i].x, uv[i].y));
            }
            for (int i = 0; i < tris; i += 3)
            {
                // A reflection turns the winding round, so swap two corners.
                t.Add(t[i] + count); t.Add(t[i + 2] + count); t.Add(t[i + 1] + count);
            }
        }

        /// <summary>Repeats the shape in a row: each copy moves by the shape's size times relative, plus constant.</summary>
        public void Array(int copies, Vector3 relative, Vector3 constant)
        {
            if (copies <= 1 || v.Count == 0) return;
            var b = Bounds();
            Vector3 step = Vector3.Scale(b.size, relative) + constant;
            int count = v.Count, tris = t.Count;
            for (int c = 1; c < copies; c++)
            {
                int start = v.Count;
                for (int i = 0; i < count; i++) { v.Add(v[i] + step * c); n.Add(n[i]); uv.Add(uv[i]); }
                for (int i = 0; i < tris; i++) t.Add(t[i] + start);
            }
        }

        /// <summary>
        /// Cuts every triangle into four. With smooth on, corners shared by several faces are joined
        /// and each new level is eased towards its neighbours, so the shape rounds off.
        /// </summary>
        public void Subdivide(int levels, bool smooth)
        {
            if (levels <= 0 || t.Count == 0) return;
            if (smooth) Weld();
            for (int level = 0; level < Mathf.Min(levels, 4); level++)
            {
                var mid = new Dictionary<long, int>();
                int Mid(int a, int b)
                {
                    long key = a < b ? ((long)a << 32) | (uint)b : ((long)b << 32) | (uint)a;
                    if (mid.TryGetValue(key, out int at)) return at;
                    v.Add((v[a] + v[b]) * 0.5f); n.Add((n[a] + n[b]).normalized); uv.Add((uv[a] + uv[b]) * 0.5f);
                    mid[key] = v.Count - 1;
                    return v.Count - 1;
                }
                var next = new List<int>(t.Count * 4);
                for (int f = 0; f < t.Count; f += 3)
                {
                    int a = t[f], b = t[f + 1], c = t[f + 2];
                    int ab = Mid(a, b), bc = Mid(b, c), ca = Mid(c, a);
                    next.AddRange(new[] { a, ab, ca, b, bc, ab, c, ca, bc, ab, bc, ca });
                }
                t.Clear();
                t.AddRange(next);
                if (smooth) Relax();
            }
        }

        void Weld()
        {
            var map = new Dictionary<Vector3Int, int>();
            var remap = new int[v.Count];
            var nv = new List<Vector3>(); var nn = new List<Vector3>(); var nuv = new List<Vector2>();
            for (int i = 0; i < v.Count; i++)
            {
                var key = Vector3Int.RoundToInt(v[i] * 10000f);
                if (!map.TryGetValue(key, out int at))
                {
                    at = nv.Count;
                    map[key] = at;
                    nv.Add(v[i]); nn.Add(Vector3.zero); nuv.Add(uv[i]);
                }
                nn[at] += n[i];
                remap[i] = at;
            }
            for (int i = 0; i < t.Count; i++) t[i] = remap[t[i]];
            v.Clear(); v.AddRange(nv);
            n.Clear(); foreach (var q in nn) n.Add(q.normalized);
            uv.Clear(); uv.AddRange(nuv);
        }

        /// <summary>Moves each corner halfway to the middle of its neighbours (edges that bound a hole stay put).</summary>
        void Relax()
        {
            var sum = new Vector3[v.Count];
            var count = new int[v.Count];
            var edgeUse = new Dictionary<long, int>();
            for (int f = 0; f < t.Count; f += 3)
                for (int e = 0; e < 3; e++)
                {
                    int a = t[f + e], b = t[f + (e + 1) % 3];
                    sum[a] += v[b]; count[a]++;
                    long key = a < b ? ((long)a << 32) | (uint)b : ((long)b << 32) | (uint)a;
                    edgeUse.TryGetValue(key, out int used);
                    edgeUse[key] = used + 1;
                }
            var fixedCorner = new bool[v.Count];
            foreach (var pair in edgeUse)
                if (pair.Value == 1) { fixedCorner[(int)(pair.Key >> 32)] = true; fixedCorner[(int)(pair.Key & 0xffffffff)] = true; }
            for (int i = 0; i < v.Count; i++)
                if (count[i] > 0 && !fixedCorner[i])
                    v[i] = Vector3.Lerp(v[i], sum[i] / count[i], 0.5f);
        }

        public Bounds Bounds()
        {
            if (v.Count == 0) return new Bounds();
            var b = new Bounds(v[0], Vector3.zero);
            foreach (var p in v) b.Encapsulate(p);
            return b;
        }

        /// <summary>Fills a Unity mesh. Flat shading gives every triangle its own corners.</summary>
        public void Fill(Mesh mesh, bool smoothShading)
        {
            mesh.Clear();
            if (v.Count > 65000 || t.Count > 65000 * 3) mesh.indexFormat = IndexFormat.UInt32;
            if (!smoothShading)
            {
                var fv = new List<Vector3>(t.Count); var fuv = new List<Vector2>(t.Count); var ft = new List<int>(t.Count);
                for (int i = 0; i < t.Count; i++) { fv.Add(v[t[i]]); fuv.Add(uv[t[i]]); ft.Add(i); }
                if (fv.Count > 65000) mesh.indexFormat = IndexFormat.UInt32;
                mesh.SetVertices(fv);
                mesh.SetUVs(0, fuv);
                mesh.SetTriangles(ft, 0);
                mesh.RecalculateNormals();
            }
            else
            {
                mesh.SetVertices(v);
                mesh.SetNormals(n);
                mesh.SetUVs(0, uv);
                mesh.SetTriangles(t, 0);
            }
            mesh.RecalculateTangents();
            mesh.RecalculateBounds();
        }
    }
}
