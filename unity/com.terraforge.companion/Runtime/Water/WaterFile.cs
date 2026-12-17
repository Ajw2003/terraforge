using System;
using UnityEngine;

namespace TerraForge
{
    /// <summary>
    /// water.json as TerraForge writes it (docs/WATER.md, "water.json"). Field names are the
    /// file's own, so JsonUtility can read it. Positions and directions are TerraForge space:
    /// turn them into Unity space with TerraForgeSpace.ToUnity, and flip the triangle winding.
    /// </summary>
    [Serializable]
    public class WaterFile
    {
        public string format;
        public int version;
        public string axes;
        public WaterBodyData[] bodies = new WaterBodyData[0];

        public const string Format = "terraforge-water";
        public const int Version = 1;

        /// <summary>Read water.json text. Throws with a plain message if it is not a water file.</summary>
        public static WaterFile FromJson(string json)
        {
            var file = JsonUtility.FromJson<WaterFile>(json);
            if (file == null || file.format != Format)
                throw new FormatException("This is not a TerraForge water.json file.");
            if (file.version > Version)
                throw new FormatException($"This water.json is version {file.version}; this package reads up to version {Version}. Update the TerraForge package.");
            if (file.bodies == null) file.bodies = new WaterBodyData[0];
            return file;
        }
    }

    /// <summary>One lake or river.</summary>
    [Serializable]
    public class WaterBodyData
    {
        public long id;
        public string name;
        /// <summary>"lake" or "river".</summary>
        public string kind;
        /// <summary>Surface height in metres (a river's is where it starts).</summary>
        public float level;
        public WaterLook look = new WaterLook();
        public WaterMeshData mesh = new WaterMeshData();

        public bool IsRiver => kind == "river";
    }

    /// <summary>The water surface at rest, in TerraForge space.</summary>
    [Serializable]
    public class WaterMeshData
    {
        /// <summary>x, y, z per corner.</summary>
        public float[] positions = new float[0];
        /// <summary>Flow (x, z) per corner in m/s; zero on lakes.</summary>
        public float[] flow = new float[0];
        /// <summary>Water depth at each corner when it was exported, metres.</summary>
        public float[] depth = new float[0];
        /// <summary>Three per triangle, TerraForge winding.</summary>
        public int[] indices = new int[0];
    }

    /// <summary>
    /// How a lake or river looks. Same fields and meaning as tf_water's WaterLook
    /// (docs/WATER.md, "Look"). Colours are linear RGB.
    /// </summary>
    [Serializable]
    public class WaterLook
    {
        /// <summary>"realistic" or "ink".</summary>
        public string style = "realistic";
        public float[] shallow_color = { 0.20f, 0.42f, 0.40f };
        public float[] deep_color = { 0.02f, 0.08f, 0.10f };
        /// <summary>How far you can see into the water, metres.</summary>
        public float clearness = 3f;
        public float foam = 0.4f;
        /// <summary>Width of the foam band along the shore, metres.</summary>
        public float foam_width = 0.6f;
        /// <summary>Wave height on a calm day, metres.</summary>
        public float wave_height = 0.04f;
        /// <summary>Length of the main wave, metres.</summary>
        public float wave_length = 4f;
        public float wind_response = 1f;
        public float choppiness = 0.4f;
        public float reflections = 1f;
        public float refraction = 0.5f;
        public float ripples = 1f;
        /// <summary>River flow speed in m/s. 0 on lakes.</summary>
        public float flow_speed;
        public float ink_lines = 0.8f;
        public int ink_tones = 4;
        public float[] ink_color = { 0.035f, 0.04f, 0.05f };
        public float[] paper_color = { 0.86f, 0.82f, 0.72f };

        public bool IsInk => style == "ink";

        public static Vector4 Rgb(float[] c, float a) =>
            c != null && c.Length >= 3 ? new Vector4(c[0], c[1], c[2], a) : new Vector4(0f, 0f, 0f, a);
    }
}
