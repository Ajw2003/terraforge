using System;
using System.Collections.Generic;
using System.Globalization;
using System.Linq;

namespace TerraForge.EditorTools
{
    /// <summary>
    /// timeline.json from TerraForge's File > Export timeline for Unity (format "terraforge-timeline",
    /// version 1, docs/TIMELINE.md). Everything is in TerraForge space; the importer turns it into Unity's.
    /// Read with MiniJson because curve names such as "position.x" are not C# field names.
    /// </summary>
    public class TimelineFile
    {
        public const string Format = "terraforge-timeline";
        public const int SupportedVersion = 1;

        public string name = "";
        public float length;
        public float fps = 30f;
        public List<CameraTrack> cameras = new List<CameraTrack>();
        public List<Shot> shots = new List<Shot>();
        public List<ObjectTrack> objects = new List<ObjectTrack>();
        public List<CharacterTrack> characters = new List<CharacterTrack>();
        public SettingsTrack settings;
        /// <summary>Sound tracks (optional "audio" key; older files have none). Sound files are in sounds/ next to timeline.json.</summary>
        public List<SoundTrack> audio = new List<SoundTrack>();

        public class Key
        {
            public float t, v, inSlope, outSlope;
            public string ease = "";
            public bool Hold => ease == "hold";
        }

        public class Target
        {
            public string kind = "";
            public long id;
            public string name = "";
            public bool IsCharacter => kind == "character";
        }

        public class CameraTrack
        {
            public long id;
            public string name = "";
            public Dictionary<string, List<Key>> curves = new Dictionary<string, List<Key>>();
        }

        public class Shot
        {
            public long camera;
            public float start, end;
        }

        public class ObjectTrack
        {
            public long track;
            public string name = "";
            public Target target = new Target();
            public Dictionary<string, List<Key>> curves = new Dictionary<string, List<Key>>();
        }

        public class Strip
        {
            public string clip = "";
            public float start, duration, clipIn, speed = 1f, easeIn, easeOut;
            public bool loop;
            public float End => start + duration;
        }

        public class CharacterTrack
        {
            public long track;
            public string name = "";
            public Target target = new Target();
            public string file = "";
            public List<Strip> clips = new List<Strip>();
        }

        public class SettingsTrack
        {
            public long track;
            public string name = "Weather";
            public Dictionary<string, List<Key>> curves = new Dictionary<string, List<Key>>();
            public Dictionary<string, float> wrap = new Dictionary<string, float>();
        }

        public class SoundStrip
        {
            public string file = "";
            public float start, duration, clipIn, volume = 1f, fadeIn, fadeOut;
            public bool loop;
            /// <summary>The placed sound it plays from (heard with distance), or null: heard everywhere.</summary>
            public long? from;
        }

        public class SoundTrack
        {
            public long track;
            public string name = "";
            public List<SoundStrip> clips = new List<SoundStrip>();
        }

        // ---------- reading ----------

        public static TimelineFile Parse(string json)
        {
            if (!(MiniJson.Parse(json) is Dictionary<string, object> d))
                throw new FormatException("timeline.json is not a JSON object.");
            string format = Str(d, "format");
            if (format != Format)
                throw new FormatException($"This is not a TerraForge timeline (format is \"{format}\").");
            int version = (int)Num(d, "version");
            if (version != SupportedVersion)
                throw new FormatException($"This timeline is version {version}; this package reads version {SupportedVersion}. Update the package.");

            var f = new TimelineFile
            {
                name = Str(d, "name"),
                length = Num(d, "length"),
                fps = Num(d, "fps", 30f),
            };
            foreach (var c in Objs(d, "cameras"))
                f.cameras.Add(new CameraTrack { id = (long)Num(c, "id"), name = Str(c, "name"), curves = Curves(c) });
            foreach (var s in Objs(d, "shots"))
                f.shots.Add(new Shot { camera = (long)Num(s, "camera"), start = Num(s, "start"), end = Num(s, "end") });
            foreach (var o in Objs(d, "objects"))
                f.objects.Add(new ObjectTrack { track = (long)Num(o, "track"), name = Str(o, "name"), target = TargetOf(o), curves = Curves(o) });
            foreach (var c in Objs(d, "characters"))
            {
                var ct = new CharacterTrack { track = (long)Num(c, "track"), name = Str(c, "name"), target = TargetOf(c), file = Str(c, "file") };
                foreach (var s in Objs(c, "clips"))
                    ct.clips.Add(new Strip
                    {
                        clip = Str(s, "clip"),
                        start = Num(s, "start"),
                        duration = Num(s, "duration"),
                        clipIn = Num(s, "clip_in"),
                        speed = Num(s, "speed", 1f),
                        loop = s.TryGetValue("loop", out object l) && l is bool b && b,
                        easeIn = Num(s, "ease_in"),
                        easeOut = Num(s, "ease_out"),
                    });
                f.characters.Add(ct);
            }
            if (d.TryGetValue("settings", out object so) && so is Dictionary<string, object> sd)
            {
                f.settings = new SettingsTrack { track = (long)Num(sd, "track"), name = Str(sd, "name"), curves = Curves(sd) };
                if (sd.TryGetValue("wrap", out object w) && w is Dictionary<string, object> wd)
                    foreach (var kv in wd)
                        if (kv.Value is double v)
                            f.settings.wrap[kv.Key] = (float)v;
            }
            foreach (var a in Objs(d, "audio"))
            {
                var at = new SoundTrack { track = (long)Num(a, "track"), name = Str(a, "name") };
                foreach (var s in Objs(a, "clips"))
                    at.clips.Add(new SoundStrip
                    {
                        file = Str(s, "file"),
                        start = Num(s, "start"),
                        duration = Num(s, "duration"),
                        clipIn = Num(s, "clip_in"),
                        volume = Num(s, "volume", 1f),
                        fadeIn = Num(s, "fade_in"),
                        fadeOut = Num(s, "fade_out"),
                        loop = s.TryGetValue("loop", out object l) && l is bool b && b,
                        from = s.TryGetValue("from", out object fr) && fr is double id ? (long)Math.Round(id) : (long?)null,
                    });
                f.audio.Add(at);
            }
            return f;
        }

        static Target TargetOf(Dictionary<string, object> d)
        {
            if (!(d.TryGetValue("target", out object t) && t is Dictionary<string, object> td))
                return new Target();
            return new Target { kind = Str(td, "kind"), id = (long)Num(td, "id"), name = Str(td, "name") };
        }

        static Dictionary<string, List<Key>> Curves(Dictionary<string, object> d)
        {
            var result = new Dictionary<string, List<Key>>();
            if (!(d.TryGetValue("curves", out object c) && c is Dictionary<string, object> cd))
                return result;
            foreach (var kv in cd)
            {
                if (!(kv.Value is List<object> keys)) continue;
                result[kv.Key] = keys.OfType<Dictionary<string, object>>()
                    .Select(k => new Key { t = Num(k, "t"), v = Num(k, "v"), inSlope = Num(k, "in"), outSlope = Num(k, "out"), ease = Str(k, "ease") })
                    .OrderBy(k => k.t)
                    .ToList();
            }
            return result;
        }

        static IEnumerable<Dictionary<string, object>> Objs(Dictionary<string, object> d, string key) =>
            d.TryGetValue(key, out object v) && v is List<object> list ? list.OfType<Dictionary<string, object>>() : Enumerable.Empty<Dictionary<string, object>>();

        static string Str(Dictionary<string, object> d, string key) =>
            d.TryGetValue(key, out object v) && v != null ? Convert.ToString(v, CultureInfo.InvariantCulture) : "";

        static float Num(Dictionary<string, object> d, string key, float fallback = 0f) =>
            d.TryGetValue(key, out object v) && v is double n ? (float)n : fallback;
    }
}
