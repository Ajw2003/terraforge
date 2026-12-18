using System;
using System.Collections.Generic;
using System.IO;
using UnityEditor;
using UnityEngine;
using UnityEngine.Rendering;

namespace TerraForge.EditorTools
{
    /// <summary>The brush of the model painter, shared by the window and the Scene view.</summary>
    public static class PaintBrush
    {
        public static bool On = true;
        public static ModelBrushTool Tool = (ModelBrushTool)EditorPrefs.GetInt("TerraForge.ModelPaint.Tool", 0);
        public static float Radius = EditorPrefs.GetFloat("TerraForge.ModelPaint.Radius", 0.05f);
        public static float Hardness = EditorPrefs.GetFloat("TerraForge.ModelPaint.Hardness", 0.2f);
        public static float Flow = EditorPrefs.GetFloat("TerraForge.ModelPaint.Flow", 0.5f);
        public static float Spacing = EditorPrefs.GetFloat("TerraForge.ModelPaint.Spacing", 0.2f);
        public static PaintChannels Channels = (PaintChannels)EditorPrefs.GetInt("TerraForge.ModelPaint.Channels", (int)PaintChannels.Colour);
        public static bool FrontOnly = EditorPrefs.GetBool("TerraForge.ModelPaint.FrontOnly", true);
        public static bool Mirror = EditorPrefs.GetBool("TerraForge.ModelPaint.Mirror", false);
        public static PaintValues Values = PaintValues.Default;
        public static int Preset = -1;

        public static Texture2D Picture;
        public static float PictureX = 0.5f, PictureY = 0.5f, PictureSize = 0.5f, PictureTurn, PictureStrength = 1f;

        public static void Save()
        {
            EditorPrefs.SetInt("TerraForge.ModelPaint.Tool", (int)Tool);
            EditorPrefs.SetFloat("TerraForge.ModelPaint.Radius", Radius);
            EditorPrefs.SetFloat("TerraForge.ModelPaint.Hardness", Hardness);
            EditorPrefs.SetFloat("TerraForge.ModelPaint.Flow", Flow);
            EditorPrefs.SetFloat("TerraForge.ModelPaint.Spacing", Spacing);
            EditorPrefs.SetInt("TerraForge.ModelPaint.Channels", (int)Channels);
            EditorPrefs.SetBool("TerraForge.ModelPaint.FrontOnly", FrontOnly);
            EditorPrefs.SetBool("TerraForge.ModelPaint.Mirror", Mirror);
        }

        public static void Use(PaintBrushPreset p, int index)
        {
            Hardness = p.hardness;
            Flow = p.flow;
            Spacing = p.spacing;
            Channels = p.channels;
            if (p.values.HasValue) Values = p.values.Value;
            Preset = index;
            if (Tool == ModelBrushTool.Project) Tool = ModelBrushTool.Paint;
            Save();
        }
    }

    /// <summary>
    /// Painting textures onto one model, like TerraForge's Paint texture tool: base colour,
    /// roughness, metal, height and glow in layers, fill layers with masks that follow the
    /// model's shape, and texture sets for Unity's Lit material. Strokes are measured in metres
    /// on the model, so they cross UV seams. While painting, the model shows the painting live
    /// through a material property block; Save writes the textures into the project.
    /// </summary>
    public class ModelPainting
    {
        public const string Root = "Assets/TerraForge/Paintings";
        public static readonly int[] Sizes = { 512, 1024, 2048 };
        const int Tile = 64;

        public static ModelPainting Current;

        /// <summary>Goes up whenever the layers, the painting or what is painted changes shape, so the window rebuilds.</summary>
        public static int Version;

        static void Bump() => Version++;

        public readonly GameObject target;
        public readonly Renderer renderer;
        public readonly Mesh mesh;
        public readonly int size;
        public readonly string folder;
        public readonly string stem;

        Vector3[] pos, nrm;
        bool[] has;
        PointGrid grid;
        Vector3[] verts;
        int[] tris;
        Bounds bounds;
        public int texelsUsed;
        public float overlap;

        int shapeSize;
        float[] edge, shade;
        bool[] shapeHas;
        public float edgeWidth, shadeReach, bumpDepth = 4f;
        float texelSpacing;

        public readonly List<PaintLayer> layers = new List<PaintLayer>();
        public int active;
        public bool onMask;
        public bool unsaved;

        Color32[] baseOut, metalOut, normalOut, glowOut;
        float[] heightOut;
        public Texture2D baseTex, metalTex, normalTex, glowTex;
        public Material material;
        readonly MaterialPropertyBlock block = new MaterialPropertyBlock();
        RectInt dirty;
        bool anyDirty;
        double lastFlush;
        bool glowUsed;

        PaintUndoState undoState;
        readonly List<IPaintUndo> undo = new List<IPaintUndo>();
        int applied;
        Stroke stroke;
        readonly List<int> near = new List<int>();

        int Count => size * size;
        float Scale
        {
            get
            {
                Vector3 s = target.transform.lossyScale;
                float m = Mathf.Max(Mathf.Abs(s.x), Mathf.Max(Mathf.Abs(s.y), Mathf.Abs(s.z)));
                return m > 1e-6f ? m : 1f;
            }
        }

        bool Urp => GraphicsSettings.currentRenderPipeline != null;
        string BaseName => Urp ? "_BaseMap" : "_MainTex";

        ModelPainting(GameObject go, int size)
        {
            target = go;
            renderer = go.GetComponent<MeshRenderer>();
            mesh = go.GetComponent<MeshFilter>().sharedMesh;
            this.size = size;
            stem = SkeletonMaker.Safe(go.name);
            folder = FolderFor(go);
        }

        // ---------- checks ----------

        public static string FolderFor(GameObject go) => Root + "/" + SkeletonMaker.Safe(go.name);

        static string LayersFolder(GameObject go) => SceneImporter.FullPath(FolderFor(go) + "/Layers~");

        public static bool HasSaved(GameObject go) => go != null && File.Exists(Path.Combine(LayersFolder(go), "painting.json"));

        /// <summary>Null when the object can be painted, or what stops it, in plain words.</summary>
        public static string CanPaint(GameObject go)
        {
            if (go == null) return "Select a model in the Scene view or the Hierarchy to paint it.";
            var mf = go.GetComponent<MeshFilter>();
            if (mf == null || go.GetComponent<MeshRenderer>() == null)
            {
                if (go.GetComponent<SkinnedMeshRenderer>() != null)
                    return go.name + " is a character with a skeleton. Paint it before it is rigged, or paint the model it came from.";
                return go.name + " has no mesh of its own. Select the part of the model you want to paint in the Hierarchy.";
            }
            if (mf.sharedMesh == null) return go.name + " has no mesh in its Mesh Filter.";
            if (mf.sharedMesh.vertexCount == 0) return go.name + "'s mesh is empty.";
            return null;
        }

        static Mesh uvChecked;
        static int uvCheckedCount = -1;
        static bool uvCheckedHas;

        public static bool HasUvs(GameObject go)
        {
            var mf = go != null ? go.GetComponent<MeshFilter>() : null;
            if (mf == null || mf.sharedMesh == null) return false;
            Mesh m = mf.sharedMesh;
            if (m == uvChecked && m.vertexCount == uvCheckedCount) return uvCheckedHas;
            var uv = new List<Vector2>();
            m.GetUVs(0, uv);
            uvChecked = m;
            uvCheckedCount = m.vertexCount;
            uvCheckedHas = uv.Count == m.vertexCount && uv.Count > 0;
            return uvCheckedHas;
        }

        /// <summary>
        /// Lays the model's faces out flat with Unity's unwrapper, on a copy of the mesh, so every
        /// face has its own place on the picture.
        /// </summary>
        public static string MakeUvs(GameObject go)
        {
            var mf = go.GetComponent<MeshFilter>();
            Mesh src = mf.sharedMesh;
            Mesh copy = UnityEngine.Object.Instantiate(src);
            copy.name = src.name + " for painting";
            if (!Unwrapping.GenerateSecondaryUVSet(copy))
            {
                UnityEngine.Object.DestroyImmediate(copy);
                return "Unity could not lay out " + go.name + "'s faces. Check the Console.";
            }
            var uv2 = new List<Vector2>();
            copy.GetUVs(1, uv2);
            if (uv2.Count != copy.vertexCount)
            {
                UnityEngine.Object.DestroyImmediate(copy);
                return "Unity could not lay out " + go.name + "'s faces.";
            }
            copy.SetUVs(0, uv2);
            uvChecked = null;
            string dir = FolderFor(go);
            SkeletonMaker.EnsureFolder(dir);
            string path = AssetDatabase.GenerateUniqueAssetPath(dir + "/" + SkeletonMaker.Safe(go.name) + " mesh.asset");
            AssetDatabase.CreateAsset(copy, path);
            Undo.RecordObject(mf, "Lay out " + go.name + " for painting");
            mf.sharedMesh = copy;
            EditorUtility.SetDirty(mf);
            return "Laid out " + go.name + "'s faces for painting, on a copy of its mesh saved beside the painting. You can undo this.";
        }

        // ---------- start, open, stop ----------

        public static string Start(GameObject go, int size)
        {
            string why = CanPaint(go);
            if (why != null) return why;
            if (!HasUvs(go)) return go.name + " has no UV layout yet. Press Lay out the faces first.";
            Current?.Stop(true);
            var p = new ModelPainting(go, size);
            string bake = p.Bake();
            if (bake != null) return bake;
            p.layers.Add(new PaintLayer { s = PaintPresets.Fill("Base", new Color(0.5f, 0.5f, 0.5f), 0.6f, 0f) });
            var paint = new PaintLayer { s = new PaintLayerSettings { name = "Paint" } };
            paint.MakePaint(p.Count);
            p.layers.Add(paint);
            p.active = 1;
            p.Begin();
            string saved = p.SaveTextures();
            p.SaveLayers();
            p.unsaved = false;
            return "Painting " + go.name + ": a grey base and an empty paint layer. Drag on the model in the Scene view. " + saved;
        }

        public static string Open(GameObject go)
        {
            string why = CanPaint(go);
            if (why != null) return why;
            string dir = LayersFolder(go);
            string json = Path.Combine(dir, "painting.json");
            if (!File.Exists(json)) return "There is no saved painting for " + go.name + ".";
            PaintingFile file;
            try { file = JsonUtility.FromJson<PaintingFile>(File.ReadAllText(json)); }
            catch (Exception e) { return "The saved painting could not be read: " + e.Message; }
            if (file == null || file.layers == null || Array.IndexOf(Sizes, file.size) < 0) return "The saved painting could not be read.";
            Current?.Stop(true);
            var p = new ModelPainting(go, file.size);
            p.edgeWidth = file.edgeWidth;
            p.shadeReach = file.shadeReach;
            p.bumpDepth = file.bumpDepth;
            string bake = p.Bake();
            if (bake != null) return bake;
            for (int k = 0; k < file.layers.Length; k++)
            {
                var L = new PaintLayer { s = file.layers[k] };
                if (!L.s.fill)
                {
                    L.colour = ReadPicture(Path.Combine(dir, k + "_colour.png"), p.size);
                    L.surface = ReadPicture(Path.Combine(dir, k + "_surface.png"), p.size);
                    L.cover = ReadPicture(Path.Combine(dir, k + "_cover.png"), p.size);
                    L.glow = ReadPicture(Path.Combine(dir, k + "_glow.png"), p.size);
                    if (L.colour == null || L.surface == null || L.cover == null || L.glow == null) L.MakePaint(p.Count);
                }
                L.maskPaint = ReadPicture(Path.Combine(dir, k + "_mask.png"), p.size);
                p.layers.Add(L);
            }
            if (p.layers.Count == 0) return "The saved painting has no layers.";
            p.active = Mathf.Clamp(file.active, 0, p.layers.Count - 1);
            p.Begin();
            p.unsaved = false;
            return "Opened the saved painting of " + go.name + " with " + p.layers.Count + " layers.";
        }

        void Begin()
        {
            int n = Count;
            baseOut = new Color32[n];
            metalOut = new Color32[n];
            normalOut = new Color32[n];
            glowOut = new Color32[n];
            heightOut = new float[n];
            baseTex = NewTexture("base colour", false);
            metalTex = NewTexture("metal and smoothness", true);
            normalTex = NewTexture("bumps", true);
            glowTex = NewTexture("glow", false);
            undoState = ScriptableObject.CreateInstance<PaintUndoState>();
            undoState.hideFlags = HideFlags.HideAndDontSave;
            Current = this;
            MakeMaterial();
            Composite(new RectInt(0, 0, size, size));
            Upload(new RectInt(0, 0, size, size));
            ShowLive();
            PaintBrush.On = true;
            Brushes.Settings.active = BrushKind.None;
            Bump();
        }

        Texture2D NewTexture(string name, bool linear) =>
            new Texture2D(size, size, TextureFormat.RGBA32, false, linear)
            {
                name = stem + " " + name,
                hideFlags = HideFlags.HideAndDontSave,
                wrapMode = TextureWrapMode.Repeat,
                filterMode = FilterMode.Bilinear,
                anisoLevel = 4,
            };

        /// <summary>Ends painting. The model keeps the textures saved last.</summary>
        public void Stop(bool quiet = false)
        {
            if (renderer != null) renderer.SetPropertyBlock(null);
            if (undoState != null)
            {
                Undo.ClearUndo(undoState);
                UnityEngine.Object.DestroyImmediate(undoState);
            }
            foreach (var t in new[] { baseTex, metalTex, normalTex, glowTex })
                if (t != null) UnityEngine.Object.DestroyImmediate(t);
            if (Current == this) Current = null;
            SceneView.RepaintAll();
            Bump();
        }

        /// <summary>Before Unity reloads scripts, enters Play mode or closes the scene: keeps the work with plain file writes.</summary>
        public void KeepWork()
        {
            if (!unsaved) return;
            try
            {
                Flush(true);
                WriteLayerFiles();
                WritePng(folder + "/" + stem + "_BaseColor.png", baseOut);
                WritePng(folder + "/" + stem + "_MetallicSmoothness.png", metalOut);
                WritePng(folder + "/" + stem + "_Normal.png", normalOut);
                if (glowUsed) WritePng(folder + "/" + stem + "_Emission.png", glowOut);
                unsaved = false;
            }
            catch (Exception e)
            {
                Debug.LogWarning("TerraForge: the model painting could not be kept: " + e.Message);
            }
        }

        // ---------- baking the model's surface onto the picture ----------

        string Bake()
        {
            verts = mesh.vertices;
            tris = mesh.triangles;
            var uvList = new List<Vector2>();
            mesh.GetUVs(0, uvList);
            Vector2[] uvs = uvList.ToArray();
            Vector3[] normals = mesh.normals;
            if (normals == null || normals.Length != verts.Length)
            {
                Mesh tmp = UnityEngine.Object.Instantiate(mesh);
                tmp.RecalculateNormals();
                normals = tmp.normals;
                UnityEngine.Object.DestroyImmediate(tmp);
            }
            if (tris.Length == 0 || uvs.Length != verts.Length) return "The model has no faces with a UV layout to paint.";
            bounds = mesh.bounds;
            int n = Count;
            pos = new Vector3[n];
            nrm = new Vector3[n];
            has = new bool[n];
            var owner = new int[n];
            for (int i = 0; i < n; i++) owner[i] = -1;
            float same = bounds.size.magnitude * 0.01f + 1e-6f;
            int clash = 0;
            double area3 = 0;
            for (int t = 0; t < tris.Length; t += 3)
            {
                if (t % 3000 == 0 && EditorUtility.DisplayCancelableProgressBar("Getting the model ready to paint", "Laying the faces onto the picture", t / (float)tris.Length))
                {
                    EditorUtility.ClearProgressBar();
                    return "Cancelled. Nothing changed.";
                }
                int a = tris[t], b = tris[t + 1], c = tris[t + 2];
                area3 += Vector3.Cross(verts[b] - verts[a], verts[c] - verts[a]).magnitude * 0.5;
                float ox = Mathf.Floor(Mathf.Min(uvs[a].x, Mathf.Min(uvs[b].x, uvs[c].x)));
                float oy = Mathf.Floor(Mathf.Min(uvs[a].y, Mathf.Min(uvs[b].y, uvs[c].y)));
                Vector2 off = new Vector2(ox, oy);
                Vector2 ua = (uvs[a] - off) * size, ub = (uvs[b] - off) * size, uc = (uvs[c] - off) * size;
                float area = (ub.x - ua.x) * (uc.y - ua.y) - (uc.x - ua.x) * (ub.y - ua.y);
                if (Mathf.Abs(area) < 1e-9f) continue;
                int x0 = Mathf.Max(0, Mathf.FloorToInt(Mathf.Min(ua.x, Mathf.Min(ub.x, uc.x)) - 0.5f));
                int x1 = Mathf.Min(size - 1, Mathf.CeilToInt(Mathf.Max(ua.x, Mathf.Max(ub.x, uc.x)) - 0.5f));
                int y0 = Mathf.Max(0, Mathf.FloorToInt(Mathf.Min(ua.y, Mathf.Min(ub.y, uc.y)) - 0.5f));
                int y1 = Mathf.Min(size - 1, Mathf.CeilToInt(Mathf.Max(ua.y, Mathf.Max(ub.y, uc.y)) - 0.5f));
                for (int y = y0; y <= y1; y++)
                {
                    float py = y + 0.5f;
                    for (int x = x0; x <= x1; x++)
                    {
                        float px = x + 0.5f;
                        float w0 = ((ub.x - px) * (uc.y - py) - (uc.x - px) * (ub.y - py)) / area;
                        float w1 = ((uc.x - px) * (ua.y - py) - (ua.x - px) * (uc.y - py)) / area;
                        float w2 = 1f - w0 - w1;
                        if (w0 < -1e-4f || w1 < -1e-4f || w2 < -1e-4f) continue;
                        Vector3 p = verts[a] * w0 + verts[b] * w1 + verts[c] * w2;
                        int i = y * size + x;
                        if (owner[i] >= 0 && (pos[i] - p).sqrMagnitude > same * same) clash++;
                        owner[i] = t;
                        pos[i] = p;
                        nrm[i] = (normals[a] * w0 + normals[b] * w1 + normals[c] * w2).normalized;
                        has[i] = true;
                    }
                }
            }
            EditorUtility.ClearProgressBar();
            int used = 0;
            for (int i = 0; i < n; i++) if (has[i]) used++;
            if (used == 0) return "None of the model's faces land on the picture. Press Lay out the faces again.";
            texelsUsed = used;
            overlap = clash / (float)used;
            texelSpacing = Mathf.Sqrt((float)area3 / used) * Scale;

            // Spread the edge texels outwards a few steps, so filtering and mip maps don't show seams.
            var add = new List<int>();
            var from = new List<int>();
            for (int pass = 0; pass < 4; pass++)
            {
                add.Clear();
                from.Clear();
                for (int y = 0; y < size; y++)
                    for (int x = 0; x < size; x++)
                    {
                        int i = y * size + x;
                        if (has[i]) continue;
                        int s = -1;
                        if (x > 0 && has[i - 1]) s = i - 1;
                        else if (x < size - 1 && has[i + 1]) s = i + 1;
                        else if (y > 0 && has[i - size]) s = i - size;
                        else if (y < size - 1 && has[i + size]) s = i + size;
                        if (s < 0) continue;
                        add.Add(i);
                        from.Add(s);
                    }
                for (int k = 0; k < add.Count; k++)
                {
                    pos[add[k]] = pos[from[k]];
                    nrm[add[k]] = nrm[from[k]];
                    has[add[k]] = true;
                }
            }
            grid = new PointGrid(pos, has, bounds, 64);
            float diag = bounds.size.magnitude * Scale;
            if (edgeWidth <= 0f) edgeWidth = Mathf.Max(diag * 0.02f, texelSpacing * 4f);
            if (shadeReach <= 0f) shadeReach = Mathf.Max(diag * 0.08f, texelSpacing * 10f);
            BakeShape();
            return null;
        }

        /// <summary>The smallest edge width that still finds neighbours on the shape maps.</summary>
        public float LeastEdgeWidth => texelSpacing * 3f * size / Mathf.Max(1, Mathf.Min(size, 256));

        /// <summary>Works out worn edges, gaps and shade from the model's shape, for smart masks.</summary>
        public void BakeShape()
        {
            shapeSize = Mathf.Min(size, 256);
            int S = shapeSize;
            int step = size / S;
            var sp = new Vector3[S * S];
            var sn = new Vector3[S * S];
            shapeHas = new bool[S * S];
            for (int y = 0; y < S; y++)
                for (int x = 0; x < S; x++)
                {
                    int j = y * S + x;
                    for (int dy = 0; dy < step && !shapeHas[j]; dy++)
                        for (int dx = 0; dx < step && !shapeHas[j]; dx++)
                        {
                            int i = (y * step + dy) * size + x * step + dx;
                            if (!has[i]) continue;
                            sp[j] = pos[i];
                            sn[j] = nrm[i];
                            shapeHas[j] = true;
                        }
                }
            float scale = Scale;
            float w = Mathf.Max(edgeWidth, LeastEdgeWidth) / scale;
            float reach = Mathf.Max(shadeReach, w * scale * 1.5f) / scale;
            float extent = Mathf.Max(bounds.size.x, Mathf.Max(bounds.size.y, bounds.size.z));
            int cells = Mathf.Clamp(Mathf.CeilToInt(extent / Mathf.Max(reach * 0.5f, 1e-5f)), 2, 48);
            var g = new PointGrid(sp, shapeHas, bounds, cells);
            edge = new float[S * S];
            shade = new float[S * S];
            var list = new List<int>();
            for (int i = 0; i < S * S; i++)
            {
                if (i % 4096 == 0)
                    EditorUtility.DisplayProgressBar("Getting the model ready to paint", "Working out the edges, gaps and shade", i / (float)(S * S));
                if (!shapeHas[i]) continue;
                Vector3 p = sp[i], nn = sn[i];
                list.Clear();
                g.Near(p, w, list);
                int stride = Mathf.Max(1, list.Count / 64);
                float e = 0f, ew = 0f;
                for (int k = i % stride; k < list.Count; k += stride)
                {
                    Vector3 d = sp[list[k]] - p;
                    float dist = d.magnitude;
                    if (dist < 1e-7f || dist > w) continue;
                    e += -Vector3.Dot(nn, d / dist);
                    ew += 1f;
                }
                edge[i] = ew > 0f ? Mathf.Clamp(e / ew * 3f, -1f, 1f) : 0f;
                list.Clear();
                g.Near(p, reach, list);
                stride = Mathf.Max(1, list.Count / 96);
                float o = 0f, ow = 0f;
                for (int k = i % stride; k < list.Count; k += stride)
                {
                    Vector3 d = sp[list[k]] - p;
                    float dist = d.magnitude;
                    if (dist < 1e-7f || dist > reach) continue;
                    float wt = 1f - dist / reach;
                    o += Mathf.Max(0f, Vector3.Dot(nn, d / dist)) * wt;
                    ow += wt;
                }
                shade[i] = ow > 0f ? Mathf.Clamp01(o / ow * 2.5f) : 0f;
            }
            EditorUtility.ClearProgressBar();
            foreach (var L in layers) L.maskDirty = true;
        }

        // ---------- masks and fills ----------

        float ShapeSample(float[] map, int x, int y)
        {
            int S = shapeSize;
            float fx = (x + 0.5f) * S / size - 0.5f, fy = (y + 0.5f) * S / size - 0.5f;
            int ix = Mathf.FloorToInt(fx), iy = Mathf.FloorToInt(fy);
            float tx = fx - ix, ty = fy - iy;
            float sum = 0f, wsum = 0f;
            for (int dy = 0; dy <= 1; dy++)
                for (int dx = 0; dx <= 1; dx++)
                {
                    int sx = Mathf.Clamp(ix + dx, 0, S - 1), sy = Mathf.Clamp(iy + dy, 0, S - 1);
                    int j = sy * S + sx;
                    if (!shapeHas[j]) continue;
                    float wt = (dx == 0 ? 1f - tx : tx) * (dy == 0 ? 1f - ty : ty) + 1e-4f;
                    sum += map[j] * wt;
                    wsum += wt;
                }
            return wsum > 0f ? sum / wsum : 0f;
        }

        void EnsureMask(PaintLayer L)
        {
            if (!L.s.hasMask) return;
            int n = Count;
            if (!L.maskDirty && L.maskBase != null && L.maskBase.Length == n) return;
            if (L.maskBase == null || L.maskBase.Length != n) L.maskBase = new float[n];
            var s = L.s;
            if (!PaintPresets.IsSmart(s.mask))
            {
                float v = s.mask == PaintMaskBase.ShowAll ? 1f : 0f;
                if (s.invert) v = 1f - v;
                for (int i = 0; i < n; i++) L.maskBase[i] = v;
                L.maskDirty = false;
                return;
            }
            Matrix4x4 l2w = target.transform.localToWorldMatrix;
            Bounds wb = renderer.bounds;
            float minY = wb.min.y, spanY = Mathf.Max(wb.size.y, 1e-5f);
            float bs = Mathf.Max(s.breakupSize, 0.001f) / Scale;
            Vector3 seedOff = new Vector3(s.seed * 17.13f, s.seed * 31.7f, s.seed * 7.31f);
            float t = 1f - s.amount;
            float half = s.softness * 0.5f + 0.002f;
            for (int y = 0; y < size; y++)
                for (int x = 0; x < size; x++)
                {
                    int i = y * size + x;
                    if (!has[i]) { L.maskBase[i] = 0f; continue; }
                    float m;
                    switch (s.mask)
                    {
                        case PaintMaskBase.WornEdges: m = Mathf.Clamp01(ShapeSample(edge, x, y)); break;
                        case PaintMaskBase.DirtInGaps: m = Mathf.Clamp01(-ShapeSample(edge, x, y)); break;
                        case PaintMaskBase.Shadowed: m = ShapeSample(shade, x, y); break;
                        case PaintMaskBase.FacingUp: m = Mathf.Clamp01(l2w.MultiplyVector(nrm[i]).normalized.y); break;
                        default: m = 1f - Mathf.Clamp01((l2w.MultiplyPoint3x4(pos[i]).y - minY) / spanY); break;
                    }
                    if (s.breakup > 0f)
                        m += (Noise(pos[i] / bs + seedOff) - 0.5f) * s.breakup * 1.5f;
                    float v = Mathf.SmoothStep(0f, 1f, Mathf.Clamp01((m - (t - half)) / (2f * half)));
                    if (s.invert) v = 1f - v;
                    L.maskBase[i] = v;
                }
            L.maskDirty = false;
        }

        static float Hash(int x, int y, int z)
        {
            unchecked
            {
                uint h = (uint)(x * 73856093) ^ (uint)(y * 19349663) ^ (uint)(z * 83492791);
                h ^= h >> 13;
                h *= 0x5bd1e995;
                h ^= h >> 15;
                return (h & 0xffffff) / (float)0xffffff;
            }
        }

        static float ValueNoise(Vector3 p)
        {
            int x = Mathf.FloorToInt(p.x), y = Mathf.FloorToInt(p.y), z = Mathf.FloorToInt(p.z);
            float fx = p.x - x, fy = p.y - y, fz = p.z - z;
            fx = fx * fx * (3f - 2f * fx);
            fy = fy * fy * (3f - 2f * fy);
            fz = fz * fz * (3f - 2f * fz);
            float c00 = Mathf.Lerp(Hash(x, y, z), Hash(x + 1, y, z), fx);
            float c10 = Mathf.Lerp(Hash(x, y + 1, z), Hash(x + 1, y + 1, z), fx);
            float c01 = Mathf.Lerp(Hash(x, y, z + 1), Hash(x + 1, y, z + 1), fx);
            float c11 = Mathf.Lerp(Hash(x, y + 1, z + 1), Hash(x + 1, y + 1, z + 1), fx);
            return Mathf.Lerp(Mathf.Lerp(c00, c10, fy), Mathf.Lerp(c01, c11, fy), fz);
        }

        static float Noise(Vector3 p) => ValueNoise(p) * 0.65f + ValueNoise(p * 2.3f + new Vector3(5.2f, 1.3f, 7.9f)) * 0.35f;

        void EnsureFill(PaintLayer L)
        {
            if (!L.s.fill) return;
            string key = L.s.fillPreset + "|" + L.s.fillPicture;
            if (key == L.fillKey) return;
            L.fillKey = key;
            L.fillPixels = null;
            Texture2D made = null;
            if (L.s.fillPreset >= 0)
            {
                made = TextureMaker.Make((TexturePreset)L.s.fillPreset, 256);
                if (made != null)
                {
                    L.fillPixels = made.GetPixels32();
                    L.fillW = made.width;
                    L.fillH = made.height;
                    UnityEngine.Object.DestroyImmediate(made);
                }
                return;
            }
            if (string.IsNullOrEmpty(L.s.fillPicture)) return;
            var tex = AssetDatabase.LoadAssetAtPath<Texture2D>(L.s.fillPicture);
            if (tex == null) return;
            L.fillPixels = ReadAny(tex, 1024, out L.fillW, out L.fillH);
        }

        /// <summary>Reads any picture, readable or not, through the graphics card.</summary>
        public static Color32[] ReadAny(Texture tex, int most, out int w, out int h)
        {
            float k = Mathf.Min(1f, most / (float)Mathf.Max(tex.width, tex.height));
            w = Mathf.Max(1, Mathf.RoundToInt(tex.width * k));
            h = Mathf.Max(1, Mathf.RoundToInt(tex.height * k));
            var rt = RenderTexture.GetTemporary(w, h, 0, RenderTextureFormat.ARGB32, RenderTextureReadWrite.sRGB);
            var was = RenderTexture.active;
            Graphics.Blit(tex, rt);
            RenderTexture.active = rt;
            var read = new Texture2D(w, h, TextureFormat.RGBA32, false, false);
            read.ReadPixels(new Rect(0, 0, w, h), 0, 0);
            read.Apply();
            RenderTexture.active = was;
            RenderTexture.ReleaseTemporary(rt);
            Color32[] px = read.GetPixels32();
            UnityEngine.Object.DestroyImmediate(read);
            return px;
        }

        // ---------- putting the layers together ----------

        static float Mix(float d, float s, float a, PaintBlend mode)
        {
            float b;
            switch (mode)
            {
                case PaintBlend.Multiply: b = d * s; break;
                case PaintBlend.Screen: b = 1f - (1f - d) * (1f - s); break;
                case PaintBlend.Overlay: b = d < 0.5f ? 2f * d * s : 1f - 2f * (1f - d) * (1f - s); break;
                default: b = s; break;
            }
            return d + (b - d) * a;
        }

        static byte B(float v) => (byte)Mathf.Clamp(Mathf.RoundToInt(v * 255f), 0, 255);

        void Composite(RectInt r)
        {
            foreach (var L in layers)
            {
                EnsureMask(L);
                EnsureFill(L);
            }
            var grey = new Color32(128, 128, 128, 255);
            for (int y = r.yMin; y < r.yMax; y++)
                for (int x = r.xMin; x < r.xMax; x++)
                {
                    int i = y * size + x;
                    if (!has[i])
                    {
                        baseOut[i] = grey;
                        metalOut[i] = new Color32(0, 0, 0, 102);
                        heightOut[i] = 0.5f;
                        glowOut[i] = new Color32(0, 0, 0, 255);
                        continue;
                    }
                    float cr = 0.5f, cg = 0.5f, cb = 0.5f, ro = 0.6f, me = 0f, he = 0.5f, gr = 0f, gg = 0f, gb = 0f;
                    for (int k = 0; k < layers.Count; k++)
                    {
                        var L = layers[k];
                        var s = L.s;
                        if (!s.shown) continue;
                        float m = s.opacity;
                        if (m <= 0f) continue;
                        if (s.hasMask && L.maskBase != null)
                        {
                            float mv = L.maskBase[i];
                            if (L.maskPaint != null)
                            {
                                var mp = L.maskPaint[i];
                                mv += (mp.r / 255f - mv) * (mp.a / 255f);
                            }
                            m *= mv;
                            if (m <= 0.0005f) continue;
                        }
                        var bl = s.blend;
                        if (s.fill)
                        {
                            var v = s.values;
                            if (s.Changes(PaintChannels.BaseColour))
                            {
                                Color c = v.baseColour;
                                if (L.fillPixels != null)
                                {
                                    float u = (x + 0.5f) / size * s.repeat, w = (y + 0.5f) / size * s.repeat;
                                    u -= Mathf.Floor(u);
                                    w -= Mathf.Floor(w);
                                    Color32 f = L.fillPixels[Mathf.Min(L.fillH - 1, (int)(w * L.fillH)) * L.fillW + Mathf.Min(L.fillW - 1, (int)(u * L.fillW))];
                                    c = new Color(c.r * f.r / 255f, c.g * f.g / 255f, c.b * f.b / 255f);
                                }
                                cr = Mix(cr, c.r, m, bl);
                                cg = Mix(cg, c.g, m, bl);
                                cb = Mix(cb, c.b, m, bl);
                            }
                            if (s.Changes(PaintChannels.Roughness)) ro = Mix(ro, v.roughness, m, bl);
                            if (s.Changes(PaintChannels.Metal)) me = Mix(me, v.metal, m, bl);
                            if (s.Changes(PaintChannels.Height)) he = Mix(he, v.height, m, bl);
                            if (s.Changes(PaintChannels.Glow))
                            {
                                gr = Mix(gr, v.glow.r, m, bl);
                                gg = Mix(gg, v.glow.g, m, bl);
                                gb = Mix(gb, v.glow.b, m, bl);
                            }
                            continue;
                        }
                        if (L.colour == null) continue;
                        var col = L.colour[i];
                        if (col.a > 0)
                        {
                            float a = m * col.a / 255f;
                            cr = Mix(cr, col.r / 255f, a, bl);
                            cg = Mix(cg, col.g / 255f, a, bl);
                            cb = Mix(cb, col.b / 255f, a, bl);
                        }
                        var cov = L.cover[i];
                        if (cov.r > 0 || cov.g > 0 || cov.b > 0)
                        {
                            var sv = L.surface[i];
                            if (cov.r > 0) ro = Mix(ro, sv.r / 255f, m * cov.r / 255f, bl);
                            if (cov.g > 0) me = Mix(me, sv.g / 255f, m * cov.g / 255f, bl);
                            if (cov.b > 0) he = Mix(he, sv.b / 255f, m * cov.b / 255f, bl);
                        }
                        var gl = L.glow[i];
                        if (gl.a > 0)
                        {
                            float a = m * gl.a / 255f;
                            gr = Mix(gr, gl.r / 255f, a, bl);
                            gg = Mix(gg, gl.g / 255f, a, bl);
                            gb = Mix(gb, gl.b / 255f, a, bl);
                        }
                    }
                    baseOut[i] = new Color32(B(cr), B(cg), B(cb), 255);
                    metalOut[i] = new Color32(B(me), 0, 0, B(1f - ro));
                    heightOut[i] = he;
                    var g = new Color32(B(gr), B(gg), B(gb), 255);
                    glowOut[i] = g;
                    if (!glowUsed && (g.r > 2 || g.g > 2 || g.b > 2)) GlowNowUsed();
                }

            // Bumps from height, a texel further out so the neighbours of changed texels follow.
            int ax = Mathf.Max(0, r.xMin - 1), bx = Mathf.Min(size, r.xMax + 1);
            int ay = Mathf.Max(0, r.yMin - 1), by = Mathf.Min(size, r.yMax + 1);
            for (int y = ay; y < by; y++)
                for (int x = ax; x < bx; x++)
                {
                    int i = y * size + x;
                    if (!has[i]) { normalOut[i] = new Color32(128, 128, 255, 255); continue; }
                    float h = heightOut[i];
                    float hl = x > 0 && has[i - 1] ? heightOut[i - 1] : h;
                    float hr = x < size - 1 && has[i + 1] ? heightOut[i + 1] : h;
                    float hd = y > 0 && has[i - size] ? heightOut[i - size] : h;
                    float hu = y < size - 1 && has[i + size] ? heightOut[i + size] : h;
                    float k = bumpDepth * size / 512f;
                    var n3 = new Vector3((hl - hr) * k, (hd - hu) * k, 1f).normalized;
                    normalOut[i] = new Color32(B(n3.x * 0.5f + 0.5f), B(n3.y * 0.5f + 0.5f), B(n3.z * 0.5f + 0.5f), 255);
                }
        }

        void GlowNowUsed()
        {
            glowUsed = true;
            if (material == null) return;
            material.EnableKeyword("_EMISSION");
            material.SetColor("_EmissionColor", Color.white);
            material.globalIlluminationFlags = MaterialGlobalIlluminationFlags.RealtimeEmissive;
            EditorUtility.SetDirty(material);
        }

        void Upload(RectInt r)
        {
            r = Expand(r, 1);
            Put(baseTex, baseOut, r);
            Put(metalTex, metalOut, r);
            Put(normalTex, normalOut, r);
            Put(glowTex, glowOut, r);
        }

        RectInt Expand(RectInt r, int by)
        {
            int x0 = Mathf.Max(0, r.xMin - by), y0 = Mathf.Max(0, r.yMin - by);
            int x1 = Mathf.Min(size, r.xMax + by), y1 = Mathf.Min(size, r.yMax + by);
            return new RectInt(x0, y0, x1 - x0, y1 - y0);
        }

        void Put(Texture2D t, Color32[] src, RectInt r)
        {
            if (t == null || r.width <= 0 || r.height <= 0) return;
            var part = new Color32[r.width * r.height];
            for (int row = 0; row < r.height; row++)
                Array.Copy(src, (r.y + row) * size + r.x, part, row * r.width, r.width);
            t.SetPixels32(r.x, r.y, r.width, r.height, part);
            t.Apply(false);
        }

        public void MarkDirty(RectInt r)
        {
            if (!anyDirty) { dirty = r; anyDirty = true; return; }
            int x0 = Mathf.Min(dirty.xMin, r.xMin), y0 = Mathf.Min(dirty.yMin, r.yMin);
            int x1 = Mathf.Max(dirty.xMax, r.xMax), y1 = Mathf.Max(dirty.yMax, r.yMax);
            dirty = new RectInt(x0, y0, x1 - x0, y1 - y0);
        }

        public void MarkAll() => Refresh(true);

        /// <summary>Puts the whole painting together again on the next update.</summary>
        public void Refresh(bool masks)
        {
            if (masks) foreach (var L in layers) L.maskDirty = true;
            MarkDirty(new RectInt(0, 0, size, size));
            unsaved = true;
        }

        /// <summary>Puts changed parts on the model, at most about 20 times a second unless forced.</summary>
        public void Flush(bool force = false)
        {
            if (!anyDirty) return;
            double now = EditorApplication.timeSinceStartup;
            if (!force && now - lastFlush < 1.0 / 20.0) return;
            lastFlush = now;
            RectInt r = dirty;
            anyDirty = false;
            Composite(r);
            Upload(r);
            ShowLive();
            SceneView.RepaintAll();
        }

        // ---------- the material ----------

        void MakeMaterial()
        {
            SkeletonMaker.EnsureFolder(folder);
            string path = folder + "/" + stem + ".mat";
            material = AssetDatabase.LoadAssetAtPath<Material>(path);
            if (material == null)
            {
                Shader sh = Shader.Find(Urp ? "Universal Render Pipeline/Lit" : "Standard");
                if (sh == null) sh = Shader.Find("Standard");
                material = new Material(sh) { name = stem };
                AssetDatabase.CreateAsset(material, path);
            }
            if (material.HasProperty("_BaseColor")) material.SetColor("_BaseColor", Color.white);
            if (material.HasProperty("_Color")) material.SetColor("_Color", Color.white);
            if (material.HasProperty("_Smoothness")) material.SetFloat("_Smoothness", 1f);
            if (material.HasProperty("_GlossMapScale")) material.SetFloat("_GlossMapScale", 1f);
            if (material.HasProperty("_Metallic")) material.SetFloat("_Metallic", 1f);
            material.EnableKeyword(Urp ? "_METALLICSPECGLOSSMAP" : "_METALLICGLOSSMAP");
            material.EnableKeyword("_NORMALMAP");
            if (glowUsed) GlowNowUsed();
            EditorUtility.SetDirty(material);
            var mats = renderer.sharedMaterials;
            bool needed = false;
            for (int k = 0; k < mats.Length; k++) if (mats[k] != material) needed = true;
            if (needed)
            {
                Undo.RecordObject(renderer, "Paint " + target.name);
                for (int k = 0; k < mats.Length; k++) mats[k] = material;
                renderer.sharedMaterials = mats;
                EditorUtility.SetDirty(renderer);
            }
        }

        void ShowLive()
        {
            if (renderer == null) return;
            renderer.GetPropertyBlock(block);
            block.SetTexture(BaseName, baseTex);
            block.SetTexture("_MetallicGlossMap", metalTex);
            block.SetTexture("_BumpMap", normalTex);
            block.SetTexture("_EmissionMap", glowTex);
            renderer.SetPropertyBlock(block);
        }

        public bool SeveralMaterials => renderer != null && renderer.sharedMaterials.Length > 1;

        // ---------- saving ----------

        static void WritePng(string assetPath, Color32[] px)
        {
            int n = (int)Mathf.Sqrt(px.Length);
            var t = new Texture2D(n, n, TextureFormat.RGBA32, false, true);
            t.SetPixels32(px);
            t.Apply(false);
            string full = SceneImporter.FullPath(assetPath);
            Directory.CreateDirectory(Path.GetDirectoryName(full));
            File.WriteAllBytes(full, t.EncodeToPNG());
            UnityEngine.Object.DestroyImmediate(t);
        }

        static Color32[] ReadPicture(string fullPath, int size)
        {
            if (!File.Exists(fullPath)) return null;
            var t = new Texture2D(2, 2, TextureFormat.RGBA32, false, true);
            Color32[] px = null;
            if (t.LoadImage(File.ReadAllBytes(fullPath)) && t.width == size && t.height == size) px = t.GetPixels32();
            UnityEngine.Object.DestroyImmediate(t);
            return px;
        }

        Texture2D SaveOne(string name, Color32[] px, bool srgb, bool normal)
        {
            string path = folder + "/" + stem + "_" + name + ".png";
            WritePng(path, px);
            AssetDatabase.ImportAsset(path, ImportAssetOptions.ForceSynchronousImport);
            var imp = AssetImporter.GetAtPath(path) as TextureImporter;
            if (imp != null)
            {
                bool change = imp.sRGBTexture != srgb || imp.maxTextureSize < size
                    || (normal && imp.textureType != TextureImporterType.NormalMap);
                if (change)
                {
                    imp.sRGBTexture = srgb;
                    if (normal) imp.textureType = TextureImporterType.NormalMap;
                    imp.maxTextureSize = Mathf.Max(imp.maxTextureSize, size);
                    imp.SaveAndReimport();
                }
            }
            return AssetDatabase.LoadAssetAtPath<Texture2D>(path);
        }

        /// <summary>Writes the texture set for Unity's Lit material and puts it on the model's material.</summary>
        public string SaveTextures()
        {
            Flush(true);
            SkeletonMaker.EnsureFolder(folder);
            var b = SaveOne("BaseColor", baseOut, true, false);
            var m = SaveOne("MetallicSmoothness", metalOut, false, false);
            var nm = SaveOne("Normal", normalOut, false, true);
            Texture2D e = glowUsed ? SaveOne("Emission", glowOut, true, false) : null;
            if (material != null)
            {
                material.SetTexture(BaseName, b);
                material.SetTexture("_MetallicGlossMap", m);
                material.SetTexture("_BumpMap", nm);
                if (e != null)
                {
                    material.SetTexture("_EmissionMap", e);
                    GlowNowUsed();
                }
                EditorUtility.SetDirty(material);
            }
            AssetDatabase.SaveAssets();
            unsaved = false;
            return "Saved the texture set in " + folder + ".";
        }

        void WriteLayerFiles()
        {
            string dir = SceneImporter.FullPath(folder + "/Layers~");
            Directory.CreateDirectory(dir);
            foreach (string old in Directory.GetFiles(dir, "*.png")) File.Delete(old);
            var file = new PaintingFile
            {
                size = size,
                edgeWidth = edgeWidth,
                shadeReach = shadeReach,
                bumpDepth = bumpDepth,
                active = active,
                layers = new PaintLayerSettings[layers.Count],
            };
            string rel = folder + "/Layers~/";
            for (int k = 0; k < layers.Count; k++)
            {
                var L = layers[k];
                file.layers[k] = L.s;
                if (!L.s.fill && L.colour != null)
                {
                    WritePng(rel + k + "_colour.png", L.colour);
                    WritePng(rel + k + "_surface.png", L.surface);
                    WritePng(rel + k + "_cover.png", L.cover);
                    WritePng(rel + k + "_glow.png", L.glow);
                }
                if (L.maskPaint != null) WritePng(rel + k + "_mask.png", L.maskPaint);
            }
            File.WriteAllText(Path.Combine(dir, "painting.json"), JsonUtility.ToJson(file, true));
        }

        /// <summary>Keeps the layers, so the painting can be opened and changed later.</summary>
        public string SaveLayers()
        {
            WriteLayerFiles();
            return "Saved the layers in " + folder + "/Layers~ (Unity doesn't import that folder).";
        }

        [Serializable]
        class PaintingFile
        {
            public int size;
            public float edgeWidth, shadeReach, bumpDepth;
            public int active;
            public PaintLayerSettings[] layers;
        }

        // ---------- hitting the model ----------

        public bool Raycast(Ray world, out Vector3 local, out Vector3 worldPoint, out Vector3 worldNormal)
        {
            local = worldPoint = worldNormal = default;
            Matrix4x4 w2l = target.transform.worldToLocalMatrix;
            Vector3 o = w2l.MultiplyPoint3x4(world.origin);
            Vector3 d = w2l.MultiplyVector(world.direction);
            if (!bounds.IntersectRay(new Ray(o, d))) return false;
            float best = float.MaxValue;
            int hit = -1;
            for (int t = 0; t < tris.Length; t += 3)
            {
                Vector3 a = verts[tris[t]], e1 = verts[tris[t + 1]] - a, e2 = verts[tris[t + 2]] - a;
                Vector3 pv = Vector3.Cross(d, e2);
                float det = Vector3.Dot(e1, pv);
                if (Mathf.Abs(det) < 1e-12f) continue;
                float inv = 1f / det;
                Vector3 tv = o - a;
                float u = Vector3.Dot(tv, pv) * inv;
                if (u < 0f || u > 1f) continue;
                Vector3 qv = Vector3.Cross(tv, e1);
                float v = Vector3.Dot(d, qv) * inv;
                if (v < 0f || u + v > 1f) continue;
                float dist = Vector3.Dot(e2, qv) * inv;
                if (dist > 0f && dist < best)
                {
                    best = dist;
                    hit = t;
                }
            }
            if (hit < 0) return false;
            local = o + d * best;
            Vector3 fn = Vector3.Cross(verts[tris[hit + 1]] - verts[tris[hit]], verts[tris[hit + 2]] - verts[tris[hit]]);
            worldPoint = target.transform.TransformPoint(local);
            worldNormal = (target.transform.localToWorldMatrix.inverse.transpose.MultiplyVector(fn)).normalized;
            return true;
        }

        // ---------- strokes ----------

        public PaintLayer Active => active >= 0 && active < layers.Count ? layers[active] : null;

        /// <summary>Null when the chosen layer can take paint now, or why not.</summary>
        public string CannotPaint()
        {
            var L = Active;
            if (L == null) return "Pick a layer to paint on.";
            if (onMask && !L.s.hasMask) onMask = false;
            if (L.s.fill && !onMask) return L.s.name + " is a fill layer. Add a mask and paint on the mask, or pick a paint layer.";
            if (!L.s.shown) return L.s.name + " is hidden. Show it to see the paint.";
            return null;
        }

        public void BeginStroke(string label)
        {
            stroke = new Stroke { label = label, tilesX = (size + Tile - 1) / Tile };
        }

        public void EndStroke()
        {
            if (stroke == null) return;
            var s = stroke;
            stroke = null;
            if (s.saved.Count == 0) return;
            Push(s, s.label);
            unsaved = true;
            Flush(true);
        }

        /// <summary>One dab of the brush at a point on the model (model space), and its mirror if Mirror is on.</summary>
        public void Dab(Vector3 local, Camera cam, bool opposite)
        {
            if (stroke == null) BeginStroke("Paint stroke");
            Vector3 eye = target.transform.InverseTransformPoint(cam.transform.position);
            Vector3 fwd = target.transform.InverseTransformDirection(cam.transform.forward);
            float r = Mathf.Max(PaintBrush.Radius, 1e-4f) / Scale;
            DabAt(local, eye, fwd, cam.orthographic, r, opposite);
            if (PaintBrush.Mirror)
            {
                var m = new Vector3(-local.x, local.y, local.z);
                if ((m - local).sqrMagnitude > r * r * 0.25f)
                    DabAt(m, new Vector3(-eye.x, eye.y, eye.z), new Vector3(-fwd.x, fwd.y, fwd.z), cam.orthographic, r, opposite);
            }
        }

        void DabAt(Vector3 c, Vector3 eye, Vector3 fwd, bool ortho, float r, bool opposite)
        {
            var L = Active;
            if (L == null) return;
            bool mask = onMask && L.s.hasMask;
            if (!mask && L.s.fill) return;
            bool erase = (PaintBrush.Tool == ModelBrushTool.Erase) != opposite;
            if (mask && L.maskPaint == null) L.maskPaint = new Color32[Count];
            PaintChannels ch = PaintBrush.Channels;
            var v = PaintBrush.Values;
            float hard = Mathf.Clamp(PaintBrush.Hardness, 0f, 0.999f);
            float flow = Mathf.Clamp01(PaintBrush.Flow);

            var arrays = new List<Color32[]>();
            if (mask) arrays.Add(L.maskPaint);
            else
            {
                if ((ch & PaintChannels.BaseColour) != 0) arrays.Add(L.colour);
                if ((ch & (PaintChannels.Roughness | PaintChannels.Metal | PaintChannels.Height)) != 0) { arrays.Add(L.surface); arrays.Add(L.cover); }
                if ((ch & PaintChannels.Glow) != 0) arrays.Add(L.glow);
            }
            if (arrays.Count == 0) return;
            var flags = new bool[arrays.Count][];
            for (int k = 0; k < arrays.Count; k++) flags[k] = stroke.Flags(arrays[k], size);

            near.Clear();
            grid.Near(c, r, near);
            int x0 = size, y0 = size, x1 = -1, y1 = -1;
            float r2 = r * r;
            for (int q = 0; q < near.Count; q++)
            {
                int i = near[q];
                Vector3 d = pos[i] - c;
                float dd = d.sqrMagnitude;
                if (dd >= r2) continue;
                if (PaintBrush.FrontOnly)
                {
                    Vector3 view = ortho ? fwd : pos[i] - eye;
                    if (Vector3.Dot(nrm[i], view) > 0f) continue;
                }
                float t = Mathf.Sqrt(dd) / r;
                float f = t <= hard ? 1f : 1f - Mathf.SmoothStep(0f, 1f, (t - hard) / (1f - hard));
                float a = f * flow;
                if (a <= 0.002f) continue;
                int x = i % size, y = i / size;
                int tile = (y / Tile) * stroke.tilesX + x / Tile;
                for (int k = 0; k < arrays.Count; k++)
                    if (!flags[k][tile]) { flags[k][tile] = true; stroke.Keep(arrays[k], tile, size); }
                if (mask) Over(ref L.maskPaint[i], erase ? 0f : 1f, 0f, 0f, a, true);
                else PaintTexel(L, i, a, erase, ch, v);
                if (x < x0) x0 = x;
                if (y < y0) y0 = y;
                if (x > x1) x1 = x;
                if (y > y1) y1 = y;
            }
            if (x1 >= 0) MarkDirty(new RectInt(x0, y0, x1 - x0 + 1, y1 - y0 + 1));
        }

        /// <summary>Puts a colour over a texel with coverage in alpha: the more it covers, the more it shows.</summary>
        static void Over(ref Color32 c, float r, float g, float b, float a, bool oneValue)
        {
            float cov = c.a / 255f;
            float now = cov + (1f - cov) * a;
            if (now <= 0f) return;
            float keep = cov * (1f - a);
            c.r = B((c.r / 255f * keep + r * a) / now);
            if (!oneValue)
            {
                c.g = B((c.g / 255f * keep + g * a) / now);
                c.b = B((c.b / 255f * keep + b * a) / now);
            }
            c.a = B(now);
        }

        static void OverColour(ref Color32 c, Color v, float a) => Over(ref c, v.r, v.g, v.b, a, false);

        static byte Less(byte cov, float a) => B(cov / 255f * (1f - a));

        static void OverValue(ref byte value, ref byte cov, float target, float a)
        {
            float cv = cov / 255f;
            float now = cv + (1f - cv) * a;
            if (now <= 0f) return;
            value = B((value / 255f * cv * (1f - a) + target * a) / now);
            cov = B(now);
        }

        static void PaintTexel(PaintLayer L, int i, float a, bool erase, PaintChannels ch, PaintValues v)
        {
            if ((ch & PaintChannels.BaseColour) != 0)
            {
                if (erase) L.colour[i].a = Less(L.colour[i].a, a);
                else OverColour(ref L.colour[i], v.baseColour, a);
            }
            if ((ch & PaintChannels.Glow) != 0)
            {
                if (erase) L.glow[i].a = Less(L.glow[i].a, a);
                else OverColour(ref L.glow[i], v.glow, a);
            }
            if ((ch & (PaintChannels.Roughness | PaintChannels.Metal | PaintChannels.Height)) == 0) return;
            var s = L.surface[i];
            var c = L.cover[i];
            if ((ch & PaintChannels.Roughness) != 0)
            {
                if (erase) c.r = Less(c.r, a);
                else OverValue(ref s.r, ref c.r, v.roughness, a);
            }
            if ((ch & PaintChannels.Metal) != 0)
            {
                if (erase) c.g = Less(c.g, a);
                else OverValue(ref s.g, ref c.g, v.metal, a);
            }
            if ((ch & PaintChannels.Height) != 0)
            {
                if (erase) c.b = Less(c.b, a);
                else OverValue(ref s.b, ref c.b, v.height, a);
            }
            L.surface[i] = s;
            L.cover[i] = c;
        }

        /// <summary>Lays a picture onto the model as the camera sees it, into the chosen paint layer.</summary>
        public string Project(Camera cam)
        {
            var L = Active;
            if (L == null || L.s.fill) return "Pick a paint layer to project the picture onto.";
            Texture2D pic = PaintBrush.Picture;
            if (pic == null) return "Choose a picture to project first.";
            if (cam == null) return "Open a Scene view to project from.";
            Color32[] px = ReadAny(pic, 2048, out int pw, out int ph);
            BeginStroke("Project " + pic.name);
            var arrays = new List<Color32[]> { L.colour };
            PaintChannels ch = PaintBrush.Channels | PaintChannels.BaseColour;
            if ((ch & (PaintChannels.Roughness | PaintChannels.Metal | PaintChannels.Height)) != 0) { arrays.Add(L.surface); arrays.Add(L.cover); }
            if ((ch & PaintChannels.Glow) != 0) arrays.Add(L.glow);
            var flags = new bool[arrays.Count][];
            for (int k = 0; k < arrays.Count; k++) flags[k] = stroke.Flags(arrays[k], size);
            Matrix4x4 l2w = target.transform.localToWorldMatrix;
            Matrix4x4 nm = l2w.inverse.transpose;
            float camAspect = cam.aspect;
            float picAspect = pw / (float)ph;
            float hgt = Mathf.Max(PaintBrush.PictureSize, 0.01f);
            float turn = PaintBrush.PictureTurn * Mathf.Deg2Rad;
            float cs = Mathf.Cos(turn), sn = Mathf.Sin(turn);
            var v = PaintBrush.Values;
            int changed = 0;
            for (int i = 0; i < Count; i++)
            {
                if (!has[i]) continue;
                Vector3 w = l2w.MultiplyPoint3x4(pos[i]);
                Vector3 vp = cam.WorldToViewportPoint(w);
                if (vp.z <= 0f) continue;
                Vector3 toCam = cam.orthographic ? -cam.transform.forward : cam.transform.position - w;
                if (Vector3.Dot(nm.MultiplyVector(nrm[i]), toCam) <= 0f) continue;
                float dx = (vp.x - PaintBrush.PictureX) * camAspect, dy = vp.y - PaintBrush.PictureY;
                float rx = dx * cs - dy * sn, ry = dx * sn + dy * cs;
                float u = rx / (hgt * picAspect) + 0.5f, pv = ry / hgt + 0.5f;
                if (u < 0f || u >= 1f || pv < 0f || pv >= 1f) continue;
                Color32 sp = px[Mathf.Min(ph - 1, (int)(pv * ph)) * pw + Mathf.Min(pw - 1, (int)(u * pw))];
                float a = sp.a / 255f * Mathf.Clamp01(PaintBrush.PictureStrength);
                if (a <= 0.002f) continue;
                int x = i % size, y = i / size;
                int tile = (y / Tile) * stroke.tilesX + x / Tile;
                for (int k = 0; k < arrays.Count; k++)
                    if (!flags[k][tile]) { flags[k][tile] = true; stroke.Keep(arrays[k], tile, size); }
                var pvv = v;
                pvv.baseColour = new Color(sp.r / 255f, sp.g / 255f, sp.b / 255f);
                PaintTexel(L, i, a, false, ch, pvv);
                changed++;
            }
            MarkDirty(new RectInt(0, 0, size, size));
            EndStroke();
            return changed > 0
                ? "Projected " + pic.name + " onto " + target.name + ". Ctrl+Z takes it back."
                : "The picture doesn't cover any part of " + target.name + " that faces the Scene view. Move the picture or the view and try again.";
        }

        // ---------- layers ----------

        /// <summary>Call before changing the layers or a layer's settings, so Ctrl+Z can take it back.</summary>
        public void RecordLayers(string label, string coalesce = null)
        {
            if (coalesce != null && applied == undo.Count && applied > 0 && undo[applied - 1] is LayersStep last
                && last.coalesce == coalesce && EditorApplication.timeSinceStartup - last.time < 1.0)
            {
                last.time = EditorApplication.timeSinceStartup;
                unsaved = true;
                return;
            }
            var step = new LayersStep(this) { coalesce = coalesce, time = EditorApplication.timeSinceStartup };
            Push(step, label);
            unsaved = true;
        }

        /// <summary>After a layer change: puts the painting together again, and rebuilds the window when layers came or went.</summary>
        public void AfterLayersChange(bool masks, bool structure = false)
        {
            Refresh(masks);
            if (structure) Bump();
        }

        public PaintLayer NewPaintLayer(string name)
        {
            var L = new PaintLayer { s = new PaintLayerSettings { name = name } };
            L.MakePaint(Count);
            return L;
        }

        public void AddSmartMaterial(PaintSmartMaterial sm)
        {
            RecordLayers("Add " + sm.name);
            int at = active + 1;
            foreach (var s in sm.layers)
            {
                var L = new PaintLayer { s = s.Clone() };
                if (!s.fill) L.MakePaint(Count);
                layers.Insert(Mathf.Clamp(at, 0, layers.Count), L);
                at++;
            }
            active = Mathf.Clamp(at - 1, 0, layers.Count - 1);
            onMask = false;
            AfterLayersChange(true, true);
        }

        // ---------- undo ----------

        void Push(IPaintUndo step, string label)
        {
            if (applied < undo.Count) undo.RemoveRange(applied, undo.Count - applied);
            Undo.IncrementCurrentGroup();
            Undo.RecordObject(undoState, label);
            undo.Add(step);
            applied++;
            if (undo.Count > 40)
            {
                undo.RemoveAt(0);
                undoBase++;
                applied--;
            }
            undoState.step = undoBase + applied;
            Undo.SetCurrentGroupName(label);
        }

        int undoBase;

        /// <summary>Unity moved its undo list: take back or put back strokes to match.</summary>
        public void UndoMoved()
        {
            if (undoState == null) return;
            int want = undoState.step - undoBase;
            bool any = false;
            while (applied > 0 && applied > want)
            {
                undo[applied - 1].Swap(this);
                applied--;
                any = true;
            }
            while (applied < undo.Count && applied < want)
            {
                undo[applied].Swap(this);
                applied++;
                any = true;
            }
            if (!any) return;
            active = Mathf.Clamp(active, 0, layers.Count - 1);
            MarkAll();
            Flush(true);
            Bump();
        }

        interface IPaintUndo
        {
            void Swap(ModelPainting p);
        }

        class Stroke : IPaintUndo
        {
            public string label;
            public int tilesX;
            readonly Dictionary<Color32[], bool[]> flags = new Dictionary<Color32[], bool[]>();
            public readonly List<Saved> saved = new List<Saved>();

            public struct Saved
            {
                public Color32[] array;
                public int tile;
                public Color32[] data;
            }

            public bool[] Flags(Color32[] array, int size)
            {
                if (!flags.TryGetValue(array, out bool[] f))
                {
                    f = new bool[tilesX * tilesX];
                    flags[array] = f;
                }
                return f;
            }

            public void Keep(Color32[] array, int tile, int size)
            {
                var r = TileRect(tile, size);
                var data = new Color32[r.width * r.height];
                for (int row = 0; row < r.height; row++)
                    Array.Copy(array, (r.y + row) * size + r.x, data, row * r.width, r.width);
                saved.Add(new Saved { array = array, tile = tile, data = data });
            }

            RectInt TileRect(int tile, int size)
            {
                int tx = tile % tilesX, ty = tile / tilesX;
                int x = tx * Tile, y = ty * Tile;
                return new RectInt(x, y, Mathf.Min(Tile, size - x), Mathf.Min(Tile, size - y));
            }

            public void Swap(ModelPainting p)
            {
                int size = p.size;
                foreach (var s in saved)
                {
                    var r = TileRect(s.tile, size);
                    for (int row = 0; row < r.height; row++)
                    {
                        int at = (r.y + row) * size + r.x;
                        for (int k = 0; k < r.width; k++)
                        {
                            var tmp = s.array[at + k];
                            s.array[at + k] = s.data[row * r.width + k];
                            s.data[row * r.width + k] = tmp;
                        }
                    }
                }
            }
        }

        class LayersStep : IPaintUndo
        {
            public string coalesce;
            public double time;
            List<PaintLayer> order;
            List<PaintLayerSettings> settings;
            int active;
            bool onMask;

            public LayersStep(ModelPainting p)
            {
                order = new List<PaintLayer>(p.layers);
                settings = new List<PaintLayerSettings>();
                foreach (var L in p.layers) settings.Add(L.s.Clone());
                active = p.active;
                onMask = p.onMask;
            }

            public void Swap(ModelPainting p)
            {
                var nowOrder = new List<PaintLayer>(p.layers);
                var nowSettings = new List<PaintLayerSettings>();
                foreach (var L in p.layers) nowSettings.Add(L.s.Clone());
                int nowActive = p.active;
                bool nowMask = p.onMask;
                p.layers.Clear();
                p.layers.AddRange(order);
                for (int k = 0; k < order.Count; k++)
                {
                    order[k].s = settings[k];
                    order[k].fillKey = null;
                }
                p.active = active;
                p.onMask = onMask;
                order = nowOrder;
                settings = nowSettings;
                active = nowActive;
                onMask = nowMask;
            }
        }
    }

    /// <summary>Points in boxes, to find the texels near a point on the model quickly.</summary>
    public class PointGrid
    {
        readonly Vector3 min;
        readonly float cell;
        readonly int nx, ny, nz;
        readonly int[] start;
        readonly int[] items;

        public PointGrid(Vector3[] p, bool[] valid, Bounds b, int most)
        {
            Vector3 pad = Vector3.one * 1e-4f;
            min = b.min - pad;
            Vector3 s = b.size + pad * 2f;
            cell = Mathf.Max(s.x, Mathf.Max(s.y, s.z)) / Mathf.Max(1, most);
            if (cell <= 0f) cell = 1e-3f;
            nx = Mathf.Clamp(Mathf.CeilToInt(s.x / cell), 1, most);
            ny = Mathf.Clamp(Mathf.CeilToInt(s.y / cell), 1, most);
            nz = Mathf.Clamp(Mathf.CeilToInt(s.z / cell), 1, most);
            int cells = nx * ny * nz;
            var idx = new int[p.Length];
            start = new int[cells + 1];
            for (int i = 0; i < p.Length; i++)
            {
                if (!valid[i]) { idx[i] = -1; continue; }
                idx[i] = Cell(p[i]);
                start[idx[i] + 1]++;
            }
            for (int k = 1; k <= cells; k++) start[k] += start[k - 1];
            items = new int[start[cells]];
            var put = new int[cells];
            Array.Copy(start, put, cells);
            for (int i = 0; i < p.Length; i++)
                if (idx[i] >= 0) items[put[idx[i]]++] = i;
        }

        int Axis(float v, float lo, int n) => Mathf.Clamp((int)((v - lo) / cell), 0, n - 1);

        int Cell(Vector3 q) => (Axis(q.z, min.z, nz) * ny + Axis(q.y, min.y, ny)) * nx + Axis(q.x, min.x, nx);

        /// <summary>Adds every point in the boxes that reach within r of c. Check the distance yourself.</summary>
        public void Near(Vector3 c, float r, List<int> output)
        {
            int x0 = Axis(c.x - r, min.x, nx), x1 = Axis(c.x + r, min.x, nx);
            int y0 = Axis(c.y - r, min.y, ny), y1 = Axis(c.y + r, min.y, ny);
            int z0 = Axis(c.z - r, min.z, nz), z1 = Axis(c.z + r, min.z, nz);
            for (int z = z0; z <= z1; z++)
                for (int y = y0; y <= y1; y++)
                    for (int x = x0; x <= x1; x++)
                    {
                        int k = (z * ny + y) * nx + x;
                        for (int j = start[k]; j < start[k + 1]; j++) output.Add(items[j]);
                    }
        }
    }
}
