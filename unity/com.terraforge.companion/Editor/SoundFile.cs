using System;
using System.Collections.Generic;
using System.Globalization;
using System.Linq;
using UnityEngine;

namespace TerraForge.EditorTools
{
    /// <summary>
    /// sound.json from TerraForge's File > Export sound for Unity (format "terraforge-sound", version 1,
    /// docs/design/2026-12-19-scene-sound-design.md 5.9): the placed sounds and the weather's sound.
    /// Positions are in TerraForge space; the importer turns them into Unity's. Read with MiniJson
    /// because the fade curve is a list of [distance, loudness] pairs, which JsonUtility can't read.
    /// </summary>
    public class SoundFile
    {
        public const string FileName = "sound.json";
        public const string Format = "terraforge-sound";
        public const int SupportedVersion = 1;

        public List<Placed> sounds = new List<Placed>();
        public Ambience ambience = new Ambience();

        public class Placed
        {
            public long id;
            public string name = "", file = "";
            /// <summary>TerraForge space, metres.</summary>
            public Vector3 position;
            public float volume = 1f, near = 1f, far = 20f;
            public bool loop = true;
            /// <summary>(distance in metres, loudness 0..1) from 0 to far.</summary>
            public List<Vector2> curve = new List<Vector2>();
        }

        public class Layer
        {
            public string layer = "", file = "";
            public float volume = 1f;
        }

        public class WaterSpot
        {
            public string kind = "";
            /// <summary>TerraForge space, metres.</summary>
            public Vector3 position;
        }

        public class Ambience
        {
            public bool on;
            public List<Layer> layers = new List<Layer>();
            public List<WaterSpot> waterSpots = new List<WaterSpot>();
        }

        // ---------- reading ----------

        public static SoundFile Parse(string json)
        {
            if (!(MiniJson.Parse(json) is Dictionary<string, object> d))
                throw new FormatException("sound.json is not a JSON object.");
            string format = Str(d, "format");
            if (format != Format)
                throw new FormatException($"This is not a TerraForge sound file (format is \"{format}\", it should be \"{Format}\").");
            int version = (int)Num(d, "version");
            if (version > SupportedVersion)
                throw new FormatException($"sound.json is version {version}; this package reads up to version {SupportedVersion}. Update the TerraForge Companion package.");

            var f = new SoundFile();
            foreach (var s in Objs(d, "sounds"))
            {
                var p = new Placed
                {
                    id = Long(s, "id"),
                    name = Str(s, "name"),
                    file = Str(s, "file"),
                    position = Vec3(s, "position"),
                    volume = Num(s, "volume", 1f),
                    near = Num(s, "near", 1f),
                    far = Num(s, "far", 20f),
                    loop = Bool(s, "loop", true),
                };
                if (s.TryGetValue("curve", out object c) && c is List<object> points)
                    foreach (var point in points.OfType<List<object>>())
                        if (point.Count >= 2 && point[0] is double dist && point[1] is double gain)
                            p.curve.Add(new Vector2((float)dist, (float)gain));
                f.sounds.Add(p);
            }
            if (d.TryGetValue("ambience", out object a) && a is Dictionary<string, object> ad)
            {
                f.ambience.on = Bool(ad, "on", true);
                foreach (var l in Objs(ad, "layers"))
                    f.ambience.layers.Add(new Layer { layer = Str(l, "layer"), file = Str(l, "file"), volume = Num(l, "volume", 1f) });
                foreach (var w in Objs(ad, "water_spots"))
                    f.ambience.waterSpots.Add(new WaterSpot { kind = Str(w, "kind"), position = Vec3(w, "position") });
            }
            return f;
        }

        static Vector3 Vec3(Dictionary<string, object> d, string key)
        {
            if (!(d.TryGetValue(key, out object v) && v is List<object> l && l.Count >= 3))
                return Vector3.zero;
            float At(int i) => l[i] is double n ? (float)n : 0f;
            return new Vector3(At(0), At(1), At(2));
        }

        static IEnumerable<Dictionary<string, object>> Objs(Dictionary<string, object> d, string key) =>
            d.TryGetValue(key, out object v) && v is List<object> list ? list.OfType<Dictionary<string, object>>() : Enumerable.Empty<Dictionary<string, object>>();

        static string Str(Dictionary<string, object> d, string key) =>
            d.TryGetValue(key, out object v) && v != null ? Convert.ToString(v, CultureInfo.InvariantCulture) : "";

        static float Num(Dictionary<string, object> d, string key, float fallback = 0f) =>
            d.TryGetValue(key, out object v) && v is double n ? (float)n : fallback;

        /// <summary>A whole number read as a double, so ids past 16 million stay exact.</summary>
        static long Long(Dictionary<string, object> d, string key) =>
            d.TryGetValue(key, out object v) && v is double n ? (long)Math.Round(n) : 0;

        static bool Bool(Dictionary<string, object> d, string key, bool fallback) =>
            d.TryGetValue(key, out object v) && v is bool b ? b : fallback;
    }
}
