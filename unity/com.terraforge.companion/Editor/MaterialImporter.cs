using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using UnityEditor;
using UnityEngine;

namespace TerraForge.EditorTools
{
    /// <summary>The <c>&lt;name&gt;.tfmaterial.json</c> file written by TerraForge's Export for Unity (format 1).</summary>
    [Serializable]
    public class TfMaterialFile
    {
        public int format;
        public string name = "";
        public string shader = "";
        public string shader_file = "";
        public string surface = "Solid";
        public bool two_sided;
        public float cutout_level = 0.5f;
        public string box_uv_toggle = "_TFBoxUV";
        public TfMaterialTexture[] textures = new TfMaterialTexture[0];
        public TfMaterialNumber[] numbers = new TfMaterialNumber[0];
        public TfMaterialColour[] colours = new TfMaterialColour[0];
    }

    [Serializable] public class TfMaterialTexture { public string property = ""; public string label = ""; public string file = ""; public bool srgb = true; public bool normal_map; }
    [Serializable] public class TfMaterialNumber { public string property = ""; public string label = ""; public float value; }
    [Serializable] public class TfMaterialColour { public string property = ""; public string label = ""; public float[] linear = new float[3]; public float[] srgb = new float[3]; }

    /// <summary>
    /// Turns an exported TerraForge material folder into a Unity material and puts it on objects.
    /// The folder is copied under Assets/TerraForge/Materials first when it is outside the project,
    /// because Unity only compiles shaders that are inside Assets.
    /// </summary>
    public static class MaterialImporter
    {
        public const string BoxUvKeyword = "_TF_BOX_UV";

        /// <summary>Read the settings file of a material record; null and a reason when it can't be read.</summary>
        public static TfMaterialFile Read(string baseFolder, MaterialRef r, out string problem)
        {
            problem = null;
            string path = SceneBundle.Resolve(baseFolder, r.settings_file);
            if (path == null || !File.Exists(path))
            {
                problem = $"The material settings file is missing ({r.settings_file}).";
                return null;
            }
            try
            {
                var f = JsonUtility.FromJson<TfMaterialFile>(File.ReadAllText(path));
                if (f.format != 1)
                    problem = $"{r.settings_file} is format {f.format}; this package reads format 1.";
                return problem == null ? f : null;
            }
            catch (Exception e)
            {
                problem = $"{r.settings_file} could not be read: {e.Message}";
                return null;
            }
        }

        /// <summary>
        /// Make (or update) the Unity material for a record. <paramref name="baseFolder"/> is the folder
        /// the record's paths are relative to. Returns null and adds a notice when it can't.
        /// </summary>
        public static Material Load(string baseFolder, MaterialRef r, bool boxUv = true)
        {
            TfMaterialFile file = Read(baseFolder, r, out string problem);
            if (file == null)
            {
                TerraForgeNotices.Add(problem);
                return null;
            }
            string sourceFolder = SceneBundle.Resolve(baseFolder, string.IsNullOrEmpty(r.folder) ? Path.GetDirectoryName(r.settings_file) : r.folder);
            string assetFolder = InsideAssets(sourceFolder, string.IsNullOrEmpty(file.name) ? r.name : file.name);
            if (assetFolder == null)
            {
                TerraForgeNotices.Add($"The material folder {r.folder} is missing.");
                return null;
            }

            Shader shader = null;
            if (!string.IsNullOrEmpty(file.shader_file))
                shader = AssetDatabase.LoadAssetAtPath<Shader>($"{assetFolder}/{file.shader_file}");
            if (shader == null)
                shader = Shader.Find(file.shader);
            if (shader == null)
            {
                TerraForgeNotices.Add($"The shader \"{file.shader}\" for material \"{file.name}\" did not load. Check the Console for shader errors.");
                return null;
            }

            string matPath = $"{assetFolder}/{GeneratedRootSafe(file.name)}.mat";
            var mat = AssetDatabase.LoadAssetAtPath<Material>(matPath);
            bool isNew = mat == null;
            if (isNew)
                mat = new Material(shader) { name = file.name };
            else
                mat.shader = shader;
            Fill(mat, file, assetFolder, boxUv);
            if (isNew)
                AssetDatabase.CreateAsset(mat, matPath);
            else
                EditorUtility.SetDirty(mat);
            return mat;
        }

        /// <summary>Set every value the settings file lists, as the export's README says to by hand.</summary>
        static void Fill(Material mat, TfMaterialFile file, string assetFolder, bool boxUv)
        {
            foreach (var t in file.textures)
            {
                if (string.IsNullOrEmpty(t.file) || !mat.HasProperty(t.property)) continue;
                string texPath = $"{assetFolder}/Textures/{t.file}";
                if (AssetImporter.GetAtPath(texPath) is TextureImporter ti)
                {
                    var type = t.normal_map ? TextureImporterType.NormalMap : TextureImporterType.Default;
                    if (ti.textureType != type || ti.sRGBTexture != t.srgb)
                    {
                        ti.textureType = type;
                        ti.sRGBTexture = t.srgb;
                        ti.SaveAndReimport();
                    }
                }
                var tex = AssetDatabase.LoadAssetAtPath<Texture>(texPath);
                if (tex != null)
                    mat.SetTexture(t.property, tex);
                else
                    TerraForgeNotices.Add($"Material \"{file.name}\": the picture {t.file} is missing.");
            }
            foreach (var n in file.numbers)
                if (mat.HasProperty(n.property))
                    mat.SetFloat(n.property, n.value);
            // Unity's colour fields hold sRGB values and turn them linear for the shader.
            foreach (var c in file.colours)
                if (mat.HasProperty(c.property) && c.srgb != null && c.srgb.Length >= 3)
                    mat.SetColor(c.property, new Color(c.srgb[0], c.srgb[1], c.srgb[2], 1f));
            if (file.surface == "CutOut" && mat.HasProperty("_Cutoff"))
                mat.SetFloat("_Cutoff", file.cutout_level);
            // Placed objects have no texture coordinates: project the pictures from the sides of a box.
            // Characters carry their own (docs: "_TFBoxUV off").
            string toggle = string.IsNullOrEmpty(file.box_uv_toggle) ? "_TFBoxUV" : file.box_uv_toggle;
            if (mat.HasProperty(toggle))
                mat.SetFloat(toggle, boxUv ? 1f : 0f);
            if (boxUv)
                mat.EnableKeyword(BoxUvKeyword);
            else
                mat.DisableKeyword(BoxUvKeyword);
            mat.enableInstancing = true;
        }

        /// <summary>The material folder as an Assets path, copying it in first when it is outside the project.</summary>
        static string InsideAssets(string sourceFolder, string name)
        {
            if (sourceFolder == null || !Directory.Exists(sourceFolder))
                return null;
            string stored = SceneImporter.StoredPath(sourceFolder);
            if (stored.StartsWith("Assets/"))
                return stored.TrimEnd('/');
            string target = SceneImporter.EnsureFolder(SceneImporter.GeneratedRoot + "/Materials") + "/" + SceneImporter.SafeName(name);
            CopyFolder(sourceFolder, SceneImporter.FullPath(target));
            AssetDatabase.Refresh(ImportAssetOptions.ForceSynchronousImport);
            return target;
        }

        static void CopyFolder(string from, string to)
        {
            Directory.CreateDirectory(to);
            foreach (string f in Directory.GetFiles(from))
                File.Copy(f, Path.Combine(to, Path.GetFileName(f)), true);
            foreach (string d in Directory.GetDirectories(from))
                CopyFolder(d, Path.Combine(to, Path.GetFileName(d)));
        }

        static string GeneratedRootSafe(string name) => SceneImporter.SafeName(string.IsNullOrEmpty(name) ? "Material" : name);

        // ---------- putting materials on objects ----------

        /// <summary>Remember the material for an asset and put it on every object of that asset (undoable).</summary>
        public static int Assign(TerraForgeScene root, string assetId, Material mat)
        {
            Undo.RecordObject(root, "Use TerraForge material");
            root.materials.RemoveAll(m => m.asset == assetId);
            root.materials.Add(new AssetMaterial { asset = assetId, material = mat });
            int count = 0;
            foreach (var o in root.objectsParent != null ? root.objectsParent.GetComponentsInChildren<TerraForgeObject>(true) : new TerraForgeObject[0])
            {
                if (o.asset != assetId) continue;
                PutOn(o.gameObject, mat, undo: true);
                count++;
            }
            return count;
        }

        /// <summary>Put one material on every renderer of an object.</summary>
        public static void PutOn(GameObject go, Material mat, bool undo)
        {
            foreach (var r in go.GetComponentsInChildren<Renderer>(true))
            {
                if (undo) Undo.RecordObject(r, "Use TerraForge material");
                r.sharedMaterials = Enumerable.Repeat(mat, Math.Max(1, r.sharedMaterials.Length)).ToArray();
            }
        }

        /// <summary>One material record from an objects export, with the asset it belongs to.</summary>
        public class ExportMaterial
        {
            public string key;
            public string name;
            public MaterialRef material;
            public string matchedAsset;
        }

        /// <summary>
        /// Read objects.json from TerraForge's "Export objects for Unity" and match each object kind that
        /// has a material to an asset of this scene: same id, the key without its "builtin:" part, or the same name.
        /// </summary>
        public static List<ExportMaterial> FromObjectsExport(TerraForgeScene root, string objectsJsonPath, out string problem)
        {
            problem = null;
            var list = new List<ExportMaterial>();
            object doc;
            try { doc = MiniJson.Parse(File.ReadAllText(objectsJsonPath)); }
            catch (Exception e) { problem = "objects.json could not be read: " + e.Message; return list; }
            if (!(doc is Dictionary<string, object> d) || !(d.TryGetValue("objects", out object objs) && objs is List<object> arr))
            {
                problem = "This file has no objects list. Pick the objects.json in TerraForge's unity_objects folder.";
                return list;
            }
            foreach (var o in arr.OfType<Dictionary<string, object>>())
            {
                if (!o.TryGetValue("material", out object mo) || !(mo is Dictionary<string, object> m)) continue;
                var e = new ExportMaterial
                {
                    key = Str(o, "key"),
                    name = Str(o, "name"),
                    material = new MaterialRef
                    {
                        name = Str(m, "name"),
                        shader = Str(m, "shader"),
                        folder = Str(m, "folder"),
                        settings_file = Str(m, "settings_file"),
                        box_uv_toggle = Str(m, "box_uv_toggle"),
                    },
                };
                string bare = e.key.StartsWith("builtin:") ? e.key.Substring("builtin:".Length) : e.key;
                AssetInfo a = root.assets.FirstOrDefault(x => x.id == e.key)
                    ?? root.assets.FirstOrDefault(x => x.id == bare)
                    ?? root.assets.FirstOrDefault(x => !string.IsNullOrEmpty(e.name) && string.Equals(x.name, e.name, StringComparison.OrdinalIgnoreCase));
                e.matchedAsset = a?.id;
                list.Add(e);
            }
            return list;
        }

        /// <summary>TerraForge's file name for a material name (tf_material::material::file_stem).</summary>
        public static string FileStem(string name)
        {
            var chars = (name ?? "").Trim().Select(c => (c < 128 && char.IsLetterOrDigit(c)) || c == '-' ? c : '_').ToArray();
            return chars.Length == 0 ? "material" : new string(chars);
        }

        /// <summary>
        /// Put the materials of an exported character on its model: each material slot whose name matches
        /// a folder in <paramref name="materialsFolder"/> (materials/&lt;stem&gt;/&lt;stem&gt;.tfmaterial.json) gets that material.
        /// </summary>
        public static int ApplyToCharacter(GameObject model, string materialsFolder)
        {
            if (model == null || materialsFolder == null || !Directory.Exists(materialsFolder))
                return 0;
            var made = new Dictionary<string, Material>();
            int count = 0;
            foreach (var r in model.GetComponentsInChildren<Renderer>(true))
            {
                Material[] mats = r.sharedMaterials;
                bool changed = false;
                for (int i = 0; i < mats.Length; i++)
                {
                    if (mats[i] == null) continue;
                    string stem = FileStem(mats[i].name.Replace(" (Instance)", ""));
                    if (!made.TryGetValue(stem, out Material m))
                    {
                        string settings = $"{stem}/{stem}.tfmaterial.json";
                        m = File.Exists(Path.Combine(materialsFolder, settings))
                            ? Load(materialsFolder, new MaterialRef { name = stem, folder = stem, settings_file = settings }, boxUv: false)
                            : null;
                        made[stem] = m;
                    }
                    if (m == null) continue;
                    mats[i] = m;
                    changed = true;
                    count++;
                }
                if (changed)
                    r.sharedMaterials = mats;
            }
            return count;
        }

        static string Str(Dictionary<string, object> d, string k) => d.TryGetValue(k, out object v) && v is string s ? s : "";
    }
}
