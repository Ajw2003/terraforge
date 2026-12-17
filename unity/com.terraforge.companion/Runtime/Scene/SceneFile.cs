using System;
using System.Collections.Generic;
using System.IO;
using UnityEngine;

namespace TerraForge
{
    // The scene bundle format. Field names match scene.json exactly (export-notes.md, section 13),
    // so JsonUtility reads and writes it directly. Everything here is in TerraForge space.

    [Serializable]
    public class SceneFile
    {
        public string format = "terraforge-scene";
        public int version = 1;
        public string name = "";
        public string weather = "";
        public TerrainInfo terrain = new TerrainInfo();
        public AssetInfo[] assets = new AssetInfo[0];
        public ObjectInfo[] objects = new ObjectInfo[0];
        public PlantsInfo plants = new PlantsInfo();

        public const string FileName = "scene.json";
        public const string Format = "terraforge-scene";
        public const int SupportedVersion = 1;
    }

    [Serializable]
    public class TerrainInfo
    {
        public int width;
        public int depth;
        public float spacing = 1f;
        public string heights = "";
        public LayerInfo[] layers = new LayerInfo[0];
        public string ground_color = "";

        public bool Present => width >= 2 && depth >= 2 && !string.IsNullOrEmpty(heights);
        public float SizeX => (width - 1) * spacing;
        public float SizeZ => (depth - 1) * spacing;
    }

    [Serializable]
    public class LayerInfo
    {
        public string name = "";
        public float[] color = { 0.5f, 0.5f, 0.5f };
        public string weights = "";

        public Color Linear => new Color(At(0), At(1), At(2), 1f);
        float At(int i) => color != null && color.Length > i ? color[i] : 0.5f;
    }

    [Serializable]
    public class AssetInfo
    {
        public string id = "";
        public string name = "";
        public string mesh = "";
    }

    [Serializable]
    public class ObjectInfo
    {
        public long id;
        public string asset = "";
        public float x;
        public float z;
        public float ground_offset;
        public float yaw;
        public float scale = 1f;
        public float slope_follow;
    }

    [Serializable]
    public class PlantsInfo
    {
        public float cell_size = 1f;
        public int width;
        public int depth;
        public PlantKindInfo[] kinds = new PlantKindInfo[0];

        public bool Present => width > 0 && depth > 0 && kinds != null && kinds.Length > 0;
    }

    [Serializable]
    public class PlantKindInfo
    {
        public string asset = "";
        public string coverage = "";
        public float per_cell = 4f;
        public float min_scale = 0.8f;
        public float max_scale = 1.2f;
        public float stiffness = 1f;
    }

    /// <summary>Reads and writes the files of a scene bundle folder.</summary>
    public static class SceneBundle
    {
        public static SceneFile ReadScene(string folder)
        {
            string path = Path.Combine(folder, SceneFile.FileName);
            if (!File.Exists(path))
                throw new FileNotFoundException("This folder has no scene.json, so it is not a TerraForge export.", path);
            var scene = JsonUtility.FromJson<SceneFile>(File.ReadAllText(path));
            if (scene == null || scene.format != SceneFile.Format)
                throw new InvalidDataException("scene.json is not a TerraForge scene (format should be \"terraforge-scene\").");
            if (scene.version > SceneFile.SupportedVersion)
                throw new InvalidDataException(
                    $"scene.json is version {scene.version}; this package reads up to version {SceneFile.SupportedVersion}. Update the TerraForge Companion package.");
            return scene;
        }

        public static string Resolve(string folder, string relative) =>
            string.IsNullOrEmpty(relative) ? null : Path.Combine(folder, relative.Replace('/', Path.DirectorySeparatorChar));

        public static float[] ReadFloats(string path, int count)
        {
            byte[] bytes = File.ReadAllBytes(path);
            if (bytes.Length != count * 4)
                throw new InvalidDataException($"{Path.GetFileName(path)} has {bytes.Length} bytes; expected {count * 4} ({count} heights).");
            var values = new float[count];
            for (int i = 0; i < count; i++)
                values[i] = ReadF32(bytes, i * 4);
            return values;
        }

        public static void WriteFloats(string path, float[] values)
        {
            var bytes = new byte[values.Length * 4];
            for (int i = 0; i < values.Length; i++)
                WriteF32(bytes, i * 4, values[i]);
            WriteFile(path, bytes);
        }

        public static byte[] ReadBytes(string path, int count)
        {
            byte[] bytes = File.ReadAllBytes(path);
            if (bytes.Length != count)
                throw new InvalidDataException($"{Path.GetFileName(path)} has {bytes.Length} bytes; expected {count}.");
            return bytes;
        }

        /// <summary>Writes a file, first keeping a copy of the old one as "name.before-unity".</summary>
        public static void WriteFile(string path, byte[] bytes)
        {
            Directory.CreateDirectory(Path.GetDirectoryName(path));
            KeepCopy(path);
            File.WriteAllBytes(path, bytes);
        }

        public static void WriteText(string path, string text)
        {
            Directory.CreateDirectory(Path.GetDirectoryName(path));
            KeepCopy(path);
            File.WriteAllText(path, text);
        }

        static void KeepCopy(string path)
        {
            if (File.Exists(path))
                File.Copy(path, path + ".before-unity", true);
        }

        static float ReadF32(byte[] b, int at)
        {
            if (!BitConverter.IsLittleEndian)
            {
                var tmp = new[] { b[at + 3], b[at + 2], b[at + 1], b[at] };
                return BitConverter.ToSingle(tmp, 0);
            }
            return BitConverter.ToSingle(b, at);
        }

        static void WriteF32(byte[] b, int at, float v)
        {
            byte[] tmp = BitConverter.GetBytes(v);
            if (!BitConverter.IsLittleEndian)
                Array.Reverse(tmp);
            Buffer.BlockCopy(tmp, 0, b, at, 4);
        }
    }

    /// <summary>The shared noise from export-notes.md section 4, in f32 like TerraForge.</summary>
    public static class TerraForgeNoise
    {
        public static float Hash12(float px, float py)
        {
            float qx = Frac(px * 0.1031f), qy = Frac(py * 0.1030f);
            float d = qx * (qy + 33.33f) + qy * (qx + 33.33f);
            float rx = qx + d, ry = qy + d;
            return Frac((rx + ry) * rx);
        }

        public static float Frac(float v) => v - Mathf.Floor(v);
    }

    /// <summary>One plant made from coverage (export-notes.md section 13, placement rule).</summary>
    public struct PlantSpot
    {
        public float x, z, yaw, scale;
    }

    public static class PlantPlacement
    {
        public static void Cell(int kindIndex, int cx, int cz, float coverage, PlantKindInfo kind, float cellSize, List<PlantSpot> into)
        {
            if (coverage <= 0f)
                return;
            float bx = cx + 31.7f * kindIndex, bz = cz + 17.3f * kindIndex;
            int count = Mathf.FloorToInt(coverage * kind.per_cell + TerraForgeNoise.Hash12(bx + 0.5f, bz + 0.5f));
            for (int j = 0; j < count; j++)
            {
                float hx = TerraForgeNoise.Hash12(bx + 0.13f + 2.1f * j, bz + 0.71f);
                float hz = TerraForgeNoise.Hash12(bx + 0.57f, bz + 0.39f + 2.1f * j);
                float hy = TerraForgeNoise.Hash12(bx + 0.91f + 2.1f * j, bz + 0.23f + 1.3f * j);
                float hs = TerraForgeNoise.Hash12(bx + 0.37f + 1.7f * j, bz + 0.83f + 2.3f * j);
                into.Add(new PlantSpot
                {
                    x = (cx + hx) * cellSize,
                    z = (cz + hz) * cellSize,
                    yaw = hy * 360f,
                    scale = Mathf.Lerp(kind.min_scale, kind.max_scale, hs),
                });
            }
        }
    }
}
