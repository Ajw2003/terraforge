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
        /// <summary>Lakes and rivers (docs/WATER.md), relative to the bundle. Empty: no water.</summary>
        public string water = "";
        /// <summary>Placed sounds and the weather's sound (sound.json), relative to the bundle. Empty: no sound.</summary>
        public string sound = "";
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
        /// <summary>The node-graph material this asset uses (docs/MATERIALS.md). Empty settings_file: none.</summary>
        public MaterialRef material = new MaterialRef();
    }

    /// <summary>
    /// Where an exported TerraForge material lives, the same record as objects.json's
    /// <c>objects[].material</c>. Paths are relative to the file that holds the record.
    /// </summary>
    [Serializable]
    public class MaterialRef
    {
        public string name = "";
        public string shader = "";
        public string folder = "";
        public string settings_file = "";
        public string box_uv_toggle = "_TFBoxUV";

        public bool Present => !string.IsNullOrEmpty(settings_file);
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
        /// <summary>How far each plant's root sits below the ground, in metres.</summary>
        public float sink = 0.03f;
        public PlantKindInfo[] kinds = new PlantKindInfo[0];

        public bool Present => width > 0 && depth > 0 && kinds != null && kinds.Length > 0;
    }

    /// <summary>
    /// One plant kind (export-notes.md, "Plants (foliage) in Unity", section 2).
    /// Fields left out of scene.json get the kind's TerraForge numbers (see Defaults).
    /// </summary>
    [Serializable]
    public class PlantKindInfo
    {
        /// <summary>TerraForge kind id: short_grass, tall_grass, wildflowers, fern, bush, pine_tree, leafy_tree.</summary>
        public string asset = "";
        public string coverage = "";
        /// <summary>Slot size in metres: one slot holds up to per_slot plants.</summary>
        public float slot = -1f;
        public float per_slot = -1f;
        /// <summary>How far a plant may wander inside its slot, 0..1.</summary>
        public float jitter = -1f;
        public float min_scale = -1f;
        public float max_scale = -1f;
        /// <summary>Wind speed in m/s at which the top leans half of its furthest.</summary>
        public float stiffness = -1f;
        /// <summary>Small plants shrink away near this distance in metres. 0 = never.</summary>
        public float fade_distance = -1f;

        /// <summary>Fills fields that scene.json left out with this kind's TerraForge numbers.</summary>
        public PlantKindInfo WithDefaults()
        {
            var d = PlantKindTable.For(asset);
            var r = (PlantKindInfo)MemberwiseClone();
            if (r.slot <= 0f) r.slot = d.slot;
            if (r.per_slot < 0f) r.per_slot = d.per_slot;
            if (r.jitter < 0f) r.jitter = d.jitter;
            if (r.min_scale < 0f) r.min_scale = d.min_scale;
            if (r.max_scale < 0f) r.max_scale = d.max_scale;
            if (r.stiffness <= 0f) r.stiffness = d.stiffness;
            if (r.fade_distance < 0f) r.fade_distance = d.fade_distance;
            return r;
        }
    }

    /// <summary>TerraForge's plant kinds, in TerraForge's order (the order sets the kind index the hash uses).</summary>
    public static class PlantKindTable
    {
        public static readonly string[] Ids =
            { "short_grass", "tall_grass", "wildflowers", "fern", "bush", "pine_tree", "leafy_tree" };

        static readonly float[,] Numbers =
        {
            //  slot  per_slot jitter min   max    stiffness fade
            {   1f,   3f,      1f,    0.75f, 1.3f,  6f,      110f },
            {   1f,   2f,      1f,    0.75f, 1.3f,  4f,      150f },
            {   1f,   1f,      1f,    0.75f, 1.3f,  5f,      110f },
            {   1f,   0.6f,    1f,    0.75f, 1.3f,  8f,      150f },
            {   2f,   0.5f,    0.8f,  0.7f,  1.3f,  14f,     350f },
            {   4f,   1f,      0.6f,  0.75f, 1.25f, 30f,     0f },
            {   4f,   1f,      0.6f,  0.75f, 1.25f, 22f,     0f },
        };

        /// <summary>The kind index k used by the placement hash. Unknown ids come after TerraForge's own.</summary>
        public static int Index(string id, int positionInBundle)
        {
            int i = Array.IndexOf(Ids, id);
            return i >= 0 ? i : Ids.Length + positionInBundle;
        }

        public static PlantKindInfo For(string id)
        {
            int i = Mathf.Max(Array.IndexOf(Ids, id), 0);
            return new PlantKindInfo
            {
                asset = id,
                slot = Numbers[i, 0], per_slot = Numbers[i, 1], jitter = Numbers[i, 2],
                min_scale = Numbers[i, 3], max_scale = Numbers[i, 4],
                stiffness = Numbers[i, 5], fade_distance = Numbers[i, 6],
            };
        }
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

    /// <summary>
    /// TerraForge's plant hash (export-notes.md, "Plants (foliage) in Unity", section 3): pure 64-bit
    /// integer maths, so it gives exactly the same numbers as TerraForge.
    /// </summary>
    public static class PlantHash
    {
        public static float Hash(long a, long b, uint c, uint d)
        {
            unchecked
            {
                ulong h = (ulong)a * 0x9E3779B97F4A7C15UL
                        ^ (ulong)b * 0xC2B2AE3D27D4EB4FUL
                        ^ (ulong)c * 0x165667B19E3779F9UL
                        ^ (ulong)d * 0x27D4EB2F165667C5UL;
                h ^= h >> 31; h *= 0x7FB5D329728EA185UL;
                h ^= h >> 27; h *= 0x81DADEF4BC2B5B45UL;
                h ^= h >> 33;
                return (h >> 40) / 16777216f;
            }
        }
    }

    /// <summary>One plant worked out from coverage, in TerraForge space. yaw is in radians, TerraForge's turn.</summary>
    public struct PlantSpot
    {
        public float x, z, yaw, scale, phase, shade;
    }

    public static class PlantPlacement
    {
        const float TwoPi = 6.28318530718f;

        /// <summary>
        /// The plants of one slot (sx, sz) for kind index k. coverage is the 0..255 byte of the cell the slot
        /// reads (see CellOf). sizeX and sizeZ are the terrain size in metres.
        /// </summary>
        public static void Slot(int k, int sx, int sz, byte coverage, PlantKindInfo kind, float sizeX, float sizeZ, List<PlantSpot> into)
        {
            if (coverage == 0)
                return;
            float expected = coverage / 255f * kind.per_slot;
            float whole = Mathf.Floor(expected);
            int count = (int)whole + (PlantHash.Hash(sx, sz, (uint)k, 1000) < expected - whole ? 1 : 0);
            float S = kind.slot;
            for (int i = 0; i < count; i++)
            {
                uint n0 = (uint)(i * 8);
                float px = (sx + 0.5f + (PlantHash.Hash(sx, sz, (uint)k, n0 + 1) - 0.5f) * kind.jitter) * S;
                float pz = (sz + 0.5f + (PlantHash.Hash(sx, sz, (uint)k, n0 + 2) - 0.5f) * kind.jitter) * S;
                if (px < 0f || pz < 0f || px > sizeX || pz > sizeZ)
                    continue;
                into.Add(new PlantSpot
                {
                    x = px,
                    z = pz,
                    yaw = PlantHash.Hash(sx, sz, (uint)k, n0 + 3) * TwoPi,
                    scale = kind.min_scale + (kind.max_scale - kind.min_scale) * PlantHash.Hash(sx, sz, (uint)k, n0 + 4),
                    phase = PlantHash.Hash(sx, sz, (uint)k, n0 + 5) * TwoPi,
                    shade = 0.85f + 0.3f * PlantHash.Hash(sx, sz, (uint)k, n0 + 6),
                });
            }
        }

        /// <summary>The coverage cell a slot reads: floor((slot + 0.5) * S / cell_size) on each axis.</summary>
        public static int CellOf(int slotIndex, float slot, float cellSize) =>
            Mathf.FloorToInt((slotIndex + 0.5f) * slot / cellSize);

        /// <summary>Number of slots along a side: slots start at 0, S, 2S ... while still on the terrain.</summary>
        public static int SlotCount(float size, float slot) => Mathf.Max(0, Mathf.CeilToInt(size / slot));
    }
}
