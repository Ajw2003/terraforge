using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using UnityEditor;
using UnityEngine;

namespace TerraForge.EditorTools
{
    /// <summary>
    /// Sets the import settings of pictures saved by TerraForge's Render images tool.
    /// TerraForge writes terraforge-images.json next to the PNGs. When that folder is copied into
    /// Assets, each listed PNG comes in as a sprite with the settings the list gives: see-through
    /// edges, no mipmaps, exact colours, the right size and pixels per unit, and its pivot.
    /// Sprite sheets are cut into frames when the 2D Sprite package is installed.
    ///
    /// The settings are set once for each version of the list entry. If you change a picture's
    /// settings by hand afterwards, they are kept until TerraForge saves that picture again.
    /// </summary>
    public class ImageImporter : AssetPostprocessor
    {
        public const string ListName = "terraforge-images.json";
        const string Tag = "terraforge-images:";

        /// <summary>One frame of a sheet, in pixels from the bottom left.</summary>
        public struct Frame
        {
            public string name;
            public Rect rect;
        }

        /// <summary>
        /// Cuts a sheet into frames. Set by SheetCutter.cs,
        /// which only builds when the 2D Sprite package is installed. Returns an error, or null.
        /// </summary>
        public static Func<TextureImporter, IList<Frame>, Vector2, string> CutSheet;

        public static bool CanCutSheets => CutSheet != null;

        /// <summary>The list entry for one picture, read from the JSON.</summary>
        public class Entry
        {
            public string file, kind, shows, filter, compression;
            public float pixelsPerUnit = 100f;
            public Vector2 pivot = new Vector2(0.5f, 0.5f);
            public int maxSize = 2048;
            public bool mipmaps;
            public readonly List<Frame> frames = new List<Frame>();
            public string hash;

            public bool IsSheet => kind == "sprite_sheet" && frames.Count > 0;
        }

        // ---------- reading the list ----------

        /// <summary>Reads every entry of a terraforge-images.json text. Unknown fields are ignored.</summary>
        public static List<Entry> ReadList(string json, out string error)
        {
            error = null;
            var list = new List<Entry>();
            object root;
            try
            {
                root = MiniJson.Parse(json);
            }
            catch (Exception e)
            {
                error = "The picture list could not be read: " + e.Message;
                return list;
            }
            if (!(root is Dictionary<string, object> top) || Str(top, "format") != "terraforge-images")
            {
                error = "This is not a TerraForge picture list.";
                return list;
            }
            if (Num(top, "version", 0) > 1)
            {
                error = "This picture list comes from a newer TerraForge. Update the TerraForge package.";
                return list;
            }
            if (!(Get(top, "images") is List<object> images))
                return list;
            foreach (var item in images)
            {
                if (!(item is Dictionary<string, object> d) || string.IsNullOrEmpty(Str(d, "file")))
                    continue;
                var e = new Entry
                {
                    file = Str(d, "file"),
                    kind = Str(d, "kind") ?? "icon",
                    shows = Str(d, "shows") ?? "",
                    filter = Str(d, "filter") ?? "bilinear",
                    compression = Str(d, "compression") ?? "none",
                    pixelsPerUnit = Mathf.Max(0.001f, (float)Num(d, "pixels_per_unit", 100)),
                    maxSize = (int)Num(d, "max_size", 2048),
                    mipmaps = Get(d, "mipmaps") is bool b && b,
                    hash = Fnv(MiniJson.Write(d)),
                };
                if (Get(d, "pivot") is List<object> p && p.Count == 2 && p[0] is double px && p[1] is double py)
                    e.pivot = new Vector2((float)px, (float)py);
                if (Get(d, "frames") is List<object> frames)
                {
                    foreach (var f in frames)
                    {
                        if (!(f is Dictionary<string, object> fd))
                            continue;
                        e.frames.Add(new Frame
                        {
                            name = Str(fd, "name") ?? (Path.GetFileNameWithoutExtension(e.file) + "_" + e.frames.Count),
                            rect = new Rect((float)Num(fd, "x", 0), (float)Num(fd, "y", 0), (float)Num(fd, "w", 0), (float)Num(fd, "h", 0)),
                        });
                    }
                }
                list.Add(e);
            }
            return list;
        }

        /// <summary>A hash that is the same in every Unity session (string.GetHashCode may not be).</summary>
        static string Fnv(string text)
        {
            uint h = 2166136261;
            foreach (char c in text)
            {
                h ^= c;
                h *= 16777619;
            }
            return h.ToString("x8", CultureInfo.InvariantCulture);
        }

        static object Get(Dictionary<string, object> d, string key) => d.TryGetValue(key, out var v) ? v : null;
        static string Str(Dictionary<string, object> d, string key) => Get(d, key) as string;
        static double Num(Dictionary<string, object> d, string key, double fallback) => Get(d, key) is double v ? v : fallback;

        /// <summary>The list entry for a PNG in Assets, or null when its folder has no list or the list does not name it.</summary>
        public static Entry FindEntry(string assetPath)
        {
            string folder = Path.GetDirectoryName(assetPath);
            string listPath = Path.Combine(folder ?? "", ListName);
            if (!File.Exists(listPath))
                return null;
            var list = ReadList(File.ReadAllText(listPath), out string error);
            if (error != null)
            {
                TerraForgeNotices.Add($"{listPath}: {error}");
                return null;
            }
            string file = Path.GetFileName(assetPath);
            return list.Find(e => string.Equals(e.file, file, StringComparison.OrdinalIgnoreCase));
        }

        // ---------- applying ----------

        /// <summary>What importer.userData holds once the settings for this entry are set.</summary>
        static string AppliedTag(Entry e) => Tag + e.hash + (e.IsSheet && CanCutSheets ? "+frames" : "");

        void OnPreprocessTexture()
        {
            if (!assetPath.EndsWith(".png", StringComparison.OrdinalIgnoreCase))
                return;
            var importer = (TextureImporter)assetImporter;
            Entry e = FindEntry(assetPath);
            if (e == null)
                return;
            string tag = AppliedTag(e);
            if (importer.userData != null && importer.userData.StartsWith(tag, StringComparison.Ordinal))
                return; // already set; keep any change made by hand since
            Apply(importer, e);
            importer.userData = tag;
        }

        /// <summary>Sets the import settings for one entry. Does not reimport.</summary>
        public static void Apply(TextureImporter importer, Entry e)
        {
            importer.textureType = TextureImporterType.Sprite;
            importer.spriteImportMode = e.IsSheet && CanCutSheets ? SpriteImportMode.Multiple : SpriteImportMode.Single;
            importer.sRGBTexture = true;
            importer.alphaSource = TextureImporterAlphaSource.FromInput;
            importer.alphaIsTransparency = true;
            importer.mipmapEnabled = e.mipmaps;
            importer.wrapMode = TextureWrapMode.Clamp;
            importer.npotScale = TextureImporterNPOTScale.None;
            importer.filterMode = e.filter == "point" ? FilterMode.Point : FilterMode.Bilinear;
            importer.textureCompression = e.compression == "none"
                ? TextureImporterCompression.Uncompressed
                : TextureImporterCompression.CompressedHQ;
            importer.maxTextureSize = Mathf.Clamp(Mathf.NextPowerOfTwo(Mathf.Max(32, e.maxSize)), 32, 16384);
            importer.spritePixelsPerUnit = e.pixelsPerUnit;

            var settings = new TextureImporterSettings();
            importer.ReadTextureSettings(settings);
            settings.spriteMeshType = SpriteMeshType.Tight;
            settings.spriteAlignment = (int)SpriteAlignment.Custom;
            settings.spritePivot = e.pivot;
            importer.SetTextureSettings(settings);
        }

        static void OnPostprocessAllAssets(string[] imported, string[] deleted, string[] moved, string[] movedFrom)
        {
            var reimport = new List<string>();
            var toCut = new List<string>();
            foreach (string path in imported)
            {
                if (path.EndsWith("/" + ListName, StringComparison.OrdinalIgnoreCase) || path == ListName)
                {
                    // The list may arrive after the pictures: set them again now.
                    var list = ReadList(File.ReadAllText(path), out string error);
                    if (error != null)
                    {
                        TerraForgeNotices.Add($"{path}: {error}");
                        continue;
                    }
                    string folder = Path.GetDirectoryName(path)?.Replace('\\', '/');
                    foreach (var e in list)
                    {
                        string png = string.IsNullOrEmpty(folder) ? e.file : folder + "/" + e.file;
                        if (AssetImporter.GetAtPath(png) is TextureImporter ti
                            && (ti.userData == null || !ti.userData.StartsWith(AppliedTag(e), StringComparison.Ordinal)))
                            reimport.Add(png);
                    }
                }
                else if (path.EndsWith(".png", StringComparison.OrdinalIgnoreCase)
                         && AssetImporter.GetAtPath(path) is TextureImporter ti
                         && ti.userData != null && ti.userData.StartsWith(Tag, StringComparison.Ordinal)
                         && ti.userData.EndsWith("+frames", StringComparison.Ordinal))
                {
                    toCut.Add(path); // settings set, frames not cut yet
                }
            }
            if (reimport.Count == 0 && toCut.Count == 0)
                return;
            // Changing importers during an import is not allowed: do it just after.
            EditorApplication.delayCall += () =>
            {
                foreach (string png in reimport)
                    AssetDatabase.ImportAsset(png, ImportAssetOptions.ForceUpdate);
                foreach (string png in toCut)
                    CutFrames(png);
            };
        }

        static void CutFrames(string png)
        {
            if (!(AssetImporter.GetAtPath(png) is TextureImporter importer) || CutSheet == null)
                return;
            Entry e = FindEntry(png);
            if (e == null || !e.IsSheet)
                return;
            string error = CutSheet(importer, e.frames, e.pivot);
            if (error != null)
            {
                TerraForgeNotices.Add($"Could not cut {png} into frames: {error}");
                return;
            }
            // Marked done before the reimport, so the reimport does not cut it again.
            importer.userData = AppliedTag(e) + ":cut";
            importer.SaveAndReimport();
        }

        /// <summary>Adds a notice for sheets that came in as one sprite because the 2D Sprite package is missing.</summary>
        void OnPostprocessTexture(Texture2D texture)
        {
            if (CanCutSheets)
                return;
            Entry e = FindEntry(assetPath);
            if (e != null && e.IsSheet)
                TerraForgeNotices.Add(
                    $"{e.file} came in as one sprite. To cut it into its {e.frames.Count} frames, add the 2D Sprite package " +
                    "(Window > Package Manager), then right-click the picture and choose Reimport.");
        }
    }
}
