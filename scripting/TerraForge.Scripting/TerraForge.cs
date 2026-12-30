// The TerraForge scripting library: what a C# behaviour can use. Every name
// here is the same word as a box in the Logic graph (crates/tf_logic/src/vocab.rs),
// so a graph shown as C# runs as it is. MIT licence, like the rest of TerraForge.

using System;
using System.Collections.Generic;
using System.Linq;
using System.Runtime.CompilerServices;

namespace TerraForge
{
    /// <summary>A position or a direction in metres: X across, Y up, Z along.</summary>
    public struct Position : IEquatable<Position>
    {
        public float X;
        public float Y;
        public float Z;

        public Position(float x, float y, float z) { X = x; Y = y; Z = z; }

        public Position WithX(float x) => new Position(x, Y, Z);
        public Position WithY(float y) => new Position(X, y, Z);
        public Position WithZ(float z) => new Position(X, Y, z);
        public float Length => MathF.Sqrt(X * X + Y * Y + Z * Z);

        /// <summary>The same direction with a length of 1, or zero, as Unity's Vector3.normalized.</summary>
        public Position Normalized
        {
            get
            {
                float len = Length;
                return len > 1E-05f ? new Position(X / len, Y / len, Z / len) : default;
            }
        }

        public static float Dot(Position a, Position b) => a.X * b.X + a.Y * b.Y + a.Z * b.Z;

        public static Position Cross(Position a, Position b) =>
            new Position(a.Y * b.Z - a.Z * b.Y, a.Z * b.X - a.X * b.Z, a.X * b.Y - a.Y * b.X);

        /// <summary>Part way from a to b, with t kept between 0 and 1, as Vector3.Lerp.</summary>
        public static Position Lerp(Position a, Position b, float t)
        {
            t = Mathf.Clamp01(t);
            return new Position(a.X + (b.X - a.X) * t, a.Y + (b.Y - a.Y) * t, a.Z + (b.Z - a.Z) * t);
        }

        /// <summary>From moved towards to by at most most, as Vector3.MoveTowards.</summary>
        public static Position MoveTowards(Position from, Position to, float most)
        {
            float dx = to.X - from.X, dy = to.Y - from.Y, dz = to.Z - from.Z;
            float sq = dx * dx + dy * dy + dz * dz;
            if (sq == 0f || (most >= 0f && sq <= most * most)) return to;
            float dist = (float)Math.Sqrt(sq);
            return new Position(from.X + dx / dist * most, from.Y + dy / dist * most, from.Z + dz / dist * most);
        }

        public static Position operator +(Position a, Position b) => new Position(a.X + b.X, a.Y + b.Y, a.Z + b.Z);
        public static Position operator -(Position a, Position b) => new Position(a.X - b.X, a.Y - b.Y, a.Z - b.Z);
        public static Position operator *(Position a, float s) => new Position(a.X * s, a.Y * s, a.Z * s);
        public static Position operator *(float s, Position a) => a * s;

        public bool Equals(Position o) => X == o.X && Y == o.Y && Z == o.Z;
        public override bool Equals(object obj) => obj is Position p && Equals(p);
        public override int GetHashCode() => HashCode.Combine(X, Y, Z);
        public override string ToString() => $"{X}, {Y}, {Z}";
    }

    /// <summary>One thing in the running game: a placed object, a model or the player.</summary>
    /// <summary>Unity's Vector2, with the same names and answers.</summary>
    public struct Vector2 : IEquatable<Vector2>
    {
        public float x;
        public float y;

        public Vector2(float x, float y) { this.x = x; this.y = y; }

        public float magnitude => (float)Math.Sqrt(x * x + y * y);
        public float sqrMagnitude => x * x + y * y;
        public Vector2 normalized
        {
            get
            {
                float len = magnitude;
                return len > 1E-05f ? new Vector2(x / len, y / len) : default;
            }
        }

        public static float Dot(Vector2 a, Vector2 b) => a.x * b.x + a.y * b.y;

        public static Vector2 Lerp(Vector2 a, Vector2 b, float t)
        {
            t = Mathf.Clamp01(t);
            return new Vector2(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t);
        }

        /// <summary>The same vector, made no longer than maxLength, as Unity's.</summary>
        public static Vector2 ClampMagnitude(Vector2 v, float maxLength)
        {
            // In the same order as the Logic graph's glam, so both give the same digits.
            float squared = v.x * v.x + v.y * v.y;
            if (!(squared > maxLength * maxLength)) return v;
            float l = (float)Math.Sqrt(squared);
            return new Vector2(maxLength * (v.x / l), maxLength * (v.y / l));
        }

        public static Vector2 MoveTowards(Vector2 from, Vector2 to, float most)
        {
            float dx = to.x - from.x, dy = to.y - from.y;
            float sq = dx * dx + dy * dy;
            if (sq == 0f || (most >= 0f && sq <= most * most)) return to;
            float dist = (float)Math.Sqrt(sq);
            return new Vector2(from.x + dx / dist * most, from.y + dy / dist * most);
        }

        public static Vector2 operator +(Vector2 a, Vector2 b) => new Vector2(a.x + b.x, a.y + b.y);
        public static Vector2 operator -(Vector2 a, Vector2 b) => new Vector2(a.x - b.x, a.y - b.y);
        public static Vector2 operator *(Vector2 a, float s) => new Vector2(a.x * s, a.y * s);
        public static Vector2 operator *(float s, Vector2 a) => a * s;
        // Unity's == is a near match, closer than about 0.00001.
        public static bool operator ==(Vector2 a, Vector2 b) => (a - b).sqrMagnitude < 9.99999944E-11f;
        public static bool operator !=(Vector2 a, Vector2 b) => !(a == b);

        public bool Equals(Vector2 o) => x == o.x && y == o.y;
        public override bool Equals(object obj) => obj is Vector2 v && Equals(v);
        public override int GetHashCode() => HashCode.Combine(x, y);
        public override string ToString() =>
            string.Format(System.Globalization.CultureInfo.InvariantCulture, "({0:F2}, {1:F2})", x, y);
    }

    /// <summary>Unity's Color: r, g, b and a, each from 0 to 1.</summary>
    public struct Color : IEquatable<Color>
    {
        public float r;
        public float g;
        public float b;
        public float a;

        public Color(float r, float g, float b, float a) { this.r = r; this.g = g; this.b = b; this.a = a; }
        public Color(float r, float g, float b) : this(r, g, b, 1f) { }

        public static Color red => new Color(1f, 0f, 0f, 1f);
        public static Color green => new Color(0f, 1f, 0f, 1f);
        public static Color blue => new Color(0f, 0f, 1f, 1f);
        public static Color white => new Color(1f, 1f, 1f, 1f);
        public static Color black => new Color(0f, 0f, 0f, 1f);
        public static Color clear => new Color(0f, 0f, 0f, 0f);

        public static Color Lerp(Color x, Color y, float t)
        {
            t = Mathf.Clamp01(t);
            return new Color(x.r + (y.r - x.r) * t, x.g + (y.g - x.g) * t, x.b + (y.b - x.b) * t, x.a + (y.a - x.a) * t);
        }

        public static Color operator +(Color x, Color y) => new Color(x.r + y.r, x.g + y.g, x.b + y.b, x.a + y.a);
        public static Color operator -(Color x, Color y) => new Color(x.r - y.r, x.g - y.g, x.b - y.b, x.a - y.a);
        public static Color operator *(Color x, float s) => new Color(x.r * s, x.g * s, x.b * s, x.a * s);
        public static bool operator ==(Color x, Color y)
        {
            float dr = x.r - y.r, dg = x.g - y.g, db = x.b - y.b, da = x.a - y.a;
            return dr * dr + dg * dg + db * db + da * da < 9.99999944E-11f;
        }
        public static bool operator !=(Color x, Color y) => !(x == y);

        public bool Equals(Color o) => r == o.r && g == o.g && b == o.b && a == o.a;
        public override bool Equals(object obj) => obj is Color c && Equals(c);
        public override int GetHashCode() => HashCode.Combine(r, g, b, a);
        public override string ToString() =>
            string.Format(System.Globalization.CultureInfo.InvariantCulture, "RGBA({0:F3}, {1:F3}, {2:F3}, {3:F3})", r, g, b, a);
    }

    /// <summary>
    /// Which way something faces: Terra Forge's Rotation, Unity's Quaternion (x, y, z and w).
    /// Angles are degrees, turned around Z, then X, then Y, as Unity's Quaternion.Euler. A
    /// thing's front is its -Z side, the way the camera looks before it turns. Worked out
    /// step by step as crates/tf_logic/src/rotation.rs does, so a graph and its C# agree.
    /// </summary>
    public struct Rotation : IEquatable<Rotation>
    {
        public float X;
        public float Y;
        public float Z;
        public float W;

        public Rotation(float x, float y, float z, float w) { X = x; Y = y; Z = z; W = w; }

        /// <summary>No turn at all, as Unity's Quaternion.identity.</summary>
        public static Rotation Identity => new Rotation(0f, 0f, 0f, 1f);

        public static Rotation operator *(Rotation a, Rotation b) => new Rotation(
            a.W * b.X + a.X * b.W + a.Y * b.Z - a.Z * b.Y,
            a.W * b.Y + a.Y * b.W + a.Z * b.X - a.X * b.Z,
            a.W * b.Z + a.Z * b.W + a.X * b.Y - a.Y * b.X,
            a.W * b.W - a.X * b.X - a.Y * b.Y - a.Z * b.Z);

        /// <summary>A position or direction turned, as Unity's rotation * vector.</summary>
        public static Position operator *(Rotation q, Position v)
        {
            float tx = 2f * (q.Y * v.Z - q.Z * v.Y);
            float ty = 2f * (q.Z * v.X - q.X * v.Z);
            float tz = 2f * (q.X * v.Y - q.Y * v.X);
            return new Position(
                v.X + q.W * tx + (q.Y * tz - q.Z * ty),
                v.Y + q.W * ty + (q.Z * tx - q.X * tz),
                v.Z + q.W * tz + (q.X * ty - q.Y * tx));
        }

        /// <summary>From angles in degrees, as Unity's Quaternion.Euler.</summary>
        public static Rotation Euler(float x, float y, float z)
        {
            static Rotation Half(float d, int axis)
            {
                float r = d * (MathF.PI / 180f) * 0.5f;
                float s = MathF.Sin(r), c = MathF.Cos(r);
                return axis == 0 ? new Rotation(s, 0f, 0f, c) : axis == 1 ? new Rotation(0f, s, 0f, c) : new Rotation(0f, 0f, s, c);
            }
            return Half(y, 1) * Half(x, 0) * Half(z, 2);
        }

        /// <summary>The same rotation with a length of 1.</summary>
        public Rotation Normalized
        {
            get
            {
                float len = MathF.Sqrt(X * X + Y * Y + Z * Z + W * W);
                return len < 1E-06f ? Identity : new Rotation(X / len, Y / len, Z / len, W / len);
            }
        }

        /// <summary>The angles in degrees, each from 0 to 360, as Unity's eulerAngles.</summary>
        public Position EulerAngles
        {
            get
            {
                var q = Normalized;
                float x = q.X, y = q.Y, z = q.Z, w = q.W;
                float sinX = Math.Clamp(2f * (w * x - y * z), -1f, 1f);
                float ax = MathF.Asin(sinX), ay, az;
                if (MathF.Abs(sinX) > 0.9999f)
                {
                    float m00 = 1f - 2f * (y * y + z * z);
                    float m20 = 2f * (x * z - w * y);
                    ay = MathF.Atan2(-m20, m00);
                    az = 0f;
                }
                else
                {
                    ay = MathF.Atan2(2f * (x * z + w * y), 1f - 2f * (x * x + y * y));
                    az = MathF.Atan2(2f * (x * y + w * z), 1f - 2f * (x * x + z * z));
                }
                static float Wrap(float r)
                {
                    float d = (r * (180f / MathF.PI)) % 360f;
                    return d < 0f ? d + 360f : d;
                }
                return new Position(Wrap(ax), Wrap(ay), Wrap(az));
            }
        }

        /// <summary>The rotation whose front points along this direction, upright, as Quaternion.LookRotation.</summary>
        public static Rotation LookRotation(Position direction)
        {
            float flat = MathF.Sqrt(direction.X * direction.X + direction.Z * direction.Z);
            if (flat < 1E-06f && MathF.Abs(direction.Y) < 1E-06f) return Identity;
            float yaw = MathF.Atan2(-direction.X, -direction.Z) * (180f / MathF.PI);
            float pitch = MathF.Atan2(direction.Y, flat) * (180f / MathF.PI);
            return Euler(pitch, yaw, 0f);
        }

        // Unity's ==: very nearly the same numbers.
        public static bool operator ==(Rotation a, Rotation b) => a.X * b.X + a.Y * b.Y + a.Z * b.Z + a.W * b.W > 0.999999f;
        public static bool operator !=(Rotation a, Rotation b) => !(a == b);

        public bool Equals(Rotation o) => X == o.X && Y == o.Y && Z == o.Z && W == o.W;
        public override bool Equals(object obj) => obj is Rotation r && Equals(r);
        public override int GetHashCode() => HashCode.Combine(X, Y, Z, W);
        public override string ToString() =>
            string.Format(System.Globalization.CultureInfo.InvariantCulture, "({0:F5}, {1:F5}, {2:F5}, {3:F5})", X, Y, Z, W);
    }

    /// <summary>Unity's Mathf: the same names, worked out the same way.</summary>
    public static class Mathf
    {
        public const float PI = (float)Math.PI;

        public static float Abs(float f) => Math.Abs(f);
        public static int Abs(int i) => Math.Abs(i);
        public static float Min(float a, float b) => a < b ? a : b;
        public static int Min(int a, int b) => a < b ? a : b;
        public static float Max(float a, float b) => a > b ? a : b;
        public static int Max(int a, int b) => a > b ? a : b;

        public static float Clamp(float value, float min, float max)
        {
            if (value < min) value = min;
            else if (value > max) value = max;
            return value;
        }

        public static int Clamp(int value, int min, int max)
        {
            if (value < min) value = min;
            else if (value > max) value = max;
            return value;
        }

        public static float Clamp01(float value) => value < 0f ? 0f : value > 1f ? 1f : value;
        public static float Round(float f) => (float)Math.Round(f);
        public static float Floor(float f) => (float)Math.Floor(f);
        public static float Ceil(float f) => (float)Math.Ceiling(f);
        public static int RoundToInt(float f) => (int)Math.Round(f);
        public static int FloorToInt(float f) => (int)Math.Floor(f);
        public static float Sqrt(float f) => (float)Math.Sqrt(f);
        public static float Pow(float f, float p) => (float)Math.Pow(f, p);
        public static float Sin(float f) => (float)Math.Sin(f);
        public static float Cos(float f) => (float)Math.Cos(f);
        public static float Lerp(float a, float b, float t) => a + (b - a) * Clamp01(t);

        public static float MoveTowards(float current, float target, float maxDelta) =>
            Math.Abs(target - current) <= maxDelta ? target : current + (target - current >= 0f ? maxDelta : -maxDelta);
    }

    /// <summary>Unity's Debug.Log: a line in the log while playing.</summary>
    public static class Debug
    {
        public static void Log(object message) => Console.WriteLine(message?.ToString() ?? "Null");
    }

    /// <summary>How AddForce acts, as Unity's ForceMode.</summary>
    public enum ForceMode { Force, Acceleration, Impulse, VelocityChange }

    /// <summary>Where and how hard something touched, from WhenSomethingTouches(Thing other, Touch touch),
    /// as Unity's Collision: the point, the surface's normal (pointing away from other toward this
    /// thing) and how fast they came together along it, in metres a second.</summary>
    public struct Touch
    {
        public Position point;
        public Position normal;
        public float speed;
    }

    /// <summary>What Physics.Raycast hit: the thing (null for the ground), where, the surface's normal and how far.</summary>
    public struct RaycastHit
    {
        public Thing thing;
        public Position point;
        public Position normal;
        public float distance;
    }

    /// <summary>Unity's Physics: rays and overlaps, asked of the world as it is now.</summary>
    public static class Physics
    {
        /// <summary>
        /// The first solid thing, the player or the ground along a line. Things the line starts inside and
        /// trigger zones are passed through, as in Unity.
        /// </summary>
        public static bool Raycast(Position origin, Position direction, out RaycastHit hitInfo, float maxDistance = float.PositiveInfinity, int layerMask = DefaultRaycastLayers) =>
            Host.Raycast(origin, direction, out hitInfo, maxDistance, layerMask);

        public static bool Raycast(Position origin, Position direction, float maxDistance = float.PositiveInfinity, int layerMask = DefaultRaycastLayers) =>
            Host.Raycast(origin, direction, out _, maxDistance, layerMask);

        /// <summary>Every thing reaching into a ball, nearest first: solid things, trigger zones and the player.</summary>
        public static List<Thing> OverlapSphere(Position position, float radius, int layerMask = AllLayers) => Host.OverlapSphere(position, radius, layerMask);

        /// <summary>Every layer but Ignore Raycast, as Unity's.</summary>
        public const int DefaultRaycastLayers = ~(1 << 2);
        /// <summary>Every layer.</summary>
        public const int AllLayers = -1;

        /// <summary>Things on layers a and b pass through each other (or bump again with false), while playing.</summary>
        public static void IgnoreLayerCollision(int layer1, int layer2, bool ignore = true) => Host.IgnoreLayers(layer1, layer2, ignore);
    }

    /// <summary>Unity's Time: how long play has run, a step's or a frame's seconds, and the game's speed.</summary>
    public static class Time
    {
        /// <summary>Seconds of play so far, slowed by timeScale.</summary>
        public static float time => Host.Step * Host.StepSeconds;
        /// <summary>In EveryFrame the frame's seconds, slowed by timeScale; elsewhere a step's.</summary>
        public static float deltaTime => Host.InFrame ? Host.FrameSeconds : Host.StepSeconds;
        /// <summary>A step's seconds: 1/60.</summary>
        public static float fixedDeltaTime => Host.StepSeconds;
        /// <summary>How fast the game runs: 1 normal, 0.5 half, 0 stopped.</summary>
        public static float timeScale
        {
            get => Host.Speed;
            set => Host.SetSpeed(value);
        }
    }

    /// <summary>A scene, as Unity's SceneManager gives it.</summary>
    public readonly struct Scene
    {
        public readonly string name;
        internal Scene(string name) { this.name = name; }
    }

    /// <summary>Unity's SceneManager: go to another level, or ask which one is playing.</summary>
    public static class SceneManager
    {
        /// <summary>When this step ends, the scene file of this name beside this one plays in its place, from its start.</summary>
        public static void LoadScene(string sceneName) => Host.LoadScene(sceneName);
        public static Scene GetActiveScene() => new Scene(Host.SceneName);
    }

    /// <summary>Unity's PlayerPrefs: ints, floats and strings kept under a key, even after the game closes.</summary>
    public static class PlayerPrefs
    {
        public static void SetInt(string key, int value) => Host.Save(key, value);
        public static void SetFloat(string key, float value) => Host.Save(key, value);
        public static void SetString(string key, string value) => Host.Save(key, value ?? "");
        /// <summary>What is saved under key, or defaultValue when nothing is or it isn't an int.</summary>
        public static int GetInt(string key, int defaultValue = 0) =>
            key != null && Host.Saved.TryGetValue(key, out var v) && v is int i ? i : defaultValue;
        public static float GetFloat(string key, float defaultValue = 0f) =>
            key != null && Host.Saved.TryGetValue(key, out var v) && v is float f ? f : defaultValue;
        public static string GetString(string key, string defaultValue = "") =>
            key != null && Host.Saved.TryGetValue(key, out var v) && v is string t ? t : defaultValue;
        public static bool HasKey(string key) => key != null && Host.Saved.ContainsKey(key);
        public static void DeleteKey(string key) => Host.DeleteSaved(key);
        public static void DeleteAll() => Host.DeleteAllSaved();
        /// <summary>Saved values are written when play stops and after each change, so Save has nothing more to do.</summary>
        public static void Save() { }
    }

    /// <summary>
    /// Unity's JsonUtility: one of your structs as JSON text and back, each public field by its name, the same text
    /// the Logic boxes To JSON and From JSON write.
    /// </summary>
    public static class JsonUtility
    {
        const int Deepest = 16;
        static readonly System.Text.Json.JsonSerializerOptions Text = new System.Text.Json.JsonSerializerOptions
        {
            Encoder = System.Text.Encodings.Web.JavaScriptEncoder.UnsafeRelaxedJsonEscaping,
        };
        static readonly System.Globalization.CultureInfo Plain = System.Globalization.CultureInfo.InvariantCulture;

        public static string ToJson(object obj)
        {
            var sb = new System.Text.StringBuilder();
            Write(sb, obj, 0);
            return sb.ToString();
        }

        static void Write(System.Text.StringBuilder sb, object v, int depth)
        {
            switch (v)
            {
                case null:
                case Thing _:
                    sb.Append("null");
                    return;
                case bool b: sb.Append(b ? "true" : "false"); return;
                case string t: sb.Append(System.Text.Json.JsonSerializer.Serialize(t, Text)); return;
                case char c: sb.Append(System.Text.Json.JsonSerializer.Serialize(c.ToString(), Text)); return;
                case float f: sb.Append(float.IsFinite(f) ? f.ToString(Plain) : "0"); return;
                case double d: sb.Append(double.IsFinite(d) ? d.ToString(Plain) : "0"); return;
                case int i: sb.Append(i.ToString(Plain)); return;
                case Enum e: sb.Append(Convert.ToInt32(e, Plain).ToString(Plain)); return;
                case System.Collections.IList list:
                    sb.Append('[');
                    for (int n = 0; n < list.Count; n++)
                    {
                        if (n > 0) sb.Append(',');
                        Write(sb, list[n], depth + 1);
                    }
                    sb.Append(']');
                    return;
            }
            sb.Append('{');
            if (depth < Deepest)
            {
                bool first = true;
                foreach (var f in v.GetType().GetFields(System.Reflection.BindingFlags.Public | System.Reflection.BindingFlags.Instance))
                {
                    if (!first) sb.Append(',');
                    first = false;
                    sb.Append(System.Text.Json.JsonSerializer.Serialize(f.Name, Text)).Append(':');
                    Write(sb, f.GetValue(v), depth + 1);
                }
            }
            sb.Append('}');
        }

        /// <summary>A T made from JSON text: fields the text leaves out keep their default.</summary>
        public static T FromJson<T>(string json)
        {
            System.Text.Json.JsonDocument doc;
            try { doc = System.Text.Json.JsonDocument.Parse(json ?? ""); }
            catch (System.Text.Json.JsonException e)
            {
                throw new ArgumentException($"This text isn't JSON ({e.Message}), so it can't be turned into a {typeof(T).Name}.");
            }
            using (doc) return (T)Read(typeof(T), doc.RootElement, 0);
        }

        static object Read(Type t, System.Text.Json.JsonElement j, int depth)
        {
            var kind = j.ValueKind;
            double Num(System.Text.Json.JsonElement e) => e.ValueKind == System.Text.Json.JsonValueKind.Number ? e.GetDouble() : 0.0;
            if (t == typeof(int)) return (int)Num(j);
            if (t == typeof(float)) return (float)Num(j);
            if (t == typeof(double)) return Num(j);
            if (t == typeof(bool)) return kind == System.Text.Json.JsonValueKind.True;
            if (t == typeof(string)) return kind == System.Text.Json.JsonValueKind.String ? j.GetString() : "";
            if (t == typeof(char))
            {
                string c = kind == System.Text.Json.JsonValueKind.String ? j.GetString() : "";
                return string.IsNullOrEmpty(c) ? '\0' : c[0];
            }
            if (t.IsEnum) return Enum.ToObject(t, (int)Num(j));
            if (t == typeof(Thing)) return null;
            bool isList = t.IsGenericType && t.GetGenericTypeDefinition() == typeof(List<>);
            if (t.IsArray || isList)
            {
                var elem = t.IsArray ? t.GetElementType() : t.GetGenericArguments()[0];
                var items = new List<object>();
                if (kind == System.Text.Json.JsonValueKind.Array && depth < Deepest)
                    foreach (var x in j.EnumerateArray()) items.Add(Read(elem, x, depth + 1));
                if (t.IsArray)
                {
                    var arr = Array.CreateInstance(elem, items.Count);
                    for (int n = 0; n < items.Count; n++) arr.SetValue(items[n], n);
                    return arr;
                }
                var list = (System.Collections.IList)Activator.CreateInstance(t);
                foreach (var x in items) list.Add(x);
                return list;
            }
            object made = Activator.CreateInstance(t);
            foreach (var f in t.GetFields(System.Reflection.BindingFlags.Public | System.Reflection.BindingFlags.Instance))
            {
                if (kind == System.Text.Json.JsonValueKind.Object && depth < Deepest && j.TryGetProperty(f.Name, out var x))
                    f.SetValue(made, Read(f.FieldType, x, depth + 1));
                else if (f.FieldType == typeof(string) && f.GetValue(made) == null)
                    f.SetValue(made, "");
            }
            return made;
        }
    }

    /// <summary>Unity's LayerMask: layer numbers and masks from the names under Layers in the Logic list.</summary>
    public static class LayerMask
    {
        static string[] names = new string[32];

        internal static void SetNames(string[] all) => names = all;

        /// <summary>The number of the layer with this name, or -1.</summary>
        public static int NameToLayer(string layerName)
        {
            string want = (layerName ?? "").Trim();
            if (want.Length == 0) return -1;
            for (int i = 0; i < names.Length; i++)
                if (string.Equals(names[i], want, StringComparison.OrdinalIgnoreCase)) return i;
            return -1;
        }

        /// <summary>The name of layer number layer, or "".</summary>
        public static string LayerToName(int layer) => layer >= 0 && layer < names.Length ? names[layer] ?? "" : "";

        /// <summary>The layers with these names together, for Physics.Raycast and OverlapSphere.</summary>
        public static int GetMask(params string[] layerNames)
        {
            int mask = 0;
            foreach (var n in layerNames)
            {
                int l = NameToLayer(n);
                if (l >= 0) mask |= 1 << l;
            }
            return mask;
        }
    }

    /// <summary>
    /// A thing's physics body, as Unity's Rigidbody: velocity, spin, forces and gravity. Setting them works on things
    /// whose Moves is Pushed by physics.
    /// </summary>
    public sealed class Rigidbody
    {
        readonly ulong id;
        internal Rigidbody(ulong id) { this.id = id; }

        /// <summary>Metres a second.</summary>
        public Position linearVelocity
        {
            get => Host.Velocity(id);
            set => Host.SetVelocity(id, value);
        }

        /// <summary>Radians a second about X, Y and Z.</summary>
        public Position angularVelocity
        {
            get => Host.Spin(id);
            set => Host.SetSpin(id, value);
        }

        /// <summary>Weight in kg.</summary>
        public float mass => Host.Mass(id);

        /// <summary>Whether gravity pulls it.</summary>
        public bool useGravity
        {
            get => Host.Gravity(id);
            set => Host.SetGravity(id, value);
        }

        public void AddForce(Position force, ForceMode mode = ForceMode.Force) => Host.AddForce(id, force, mode);
    }

    /// <summary>Unity's KeyCode: the keys Input.GetKey can name.</summary>
    public enum KeyCode
    {
        None,
        A, B, C, D, E, F, G, H, I, J, K, L, M, N, O, P, Q, R, S, T, U, V, W, X, Y, Z,
        Alpha0, Alpha1, Alpha2, Alpha3, Alpha4, Alpha5, Alpha6, Alpha7, Alpha8, Alpha9,
        Space, Return, Escape, Tab, Backspace,
        UpArrow, DownArrow, LeftArrow, RightArrow,
        LeftShift, RightShift, LeftControl, RightControl, LeftAlt, RightAlt,
        Mouse0, Mouse1, Mouse2,
        JoystickButton0, JoystickButton1, JoystickButton2, JoystickButton3, JoystickButton4,
        JoystickButton5, JoystickButton6, JoystickButton7, JoystickButton8, JoystickButton9,
        F1, F2, F3, F4, F5, F6, F7, F8, F9, F10, F11, F12, F13, F14, F15,
    }

    /// <summary>
    /// Unity's Input: keys, the mouse, axes and buttons as this step saw them. Read it in EveryStep.
    /// Shift, Control and Alt are one key each (LeftShift and RightShift are the same).
    /// </summary>
    public static class Input
    {
        static readonly HashSet<string> held = new HashSet<string>(), down = new HashSet<string>(), up = new HashSet<string>();
        static float horizontal, vertical;
        static float AxisSpeed = 3f, StepSeconds = 1f / 60f;
        static Vector2 position, delta;
        static float wheel;
        // The first gamepad: left stick, right stick, triggers.
        static Vector2 leftStick, rightStick;
        static float leftTrigger, rightTrigger;

        // The pad's buttons in Unity's joystick button order (an Xbox pad's: A is button 0).
        static readonly string[] PadButtons = { "pada", "padb", "padx", "pady", "padlb", "padrb", "padback", "padstart", "padleftstick", "padrightstick" };

        // Unity's dead zone for joystick axes.
        static float Dead(float v) => Math.Abs(v) < 0.19f ? 0f : Math.Clamp(v, -1f, 1f);

        // The value further from 0, as Unity picks between two Input Manager entries with one name.
        static float Larger(float a, float b) => Math.Abs(b) > Math.Abs(a) ? b : a;

        static readonly (string button, string[] keys)[] Buttons =
        {
            ("Jump", new[] { "space", "pady" }),
            ("Fire1", new[] { "mouse0", "control", "pada" }),
            ("Fire2", new[] { "mouse1", "alt", "padb" }),
            ("Fire3", new[] { "mouse2", "shift", "padx" }),
            ("Submit", new[] { "enter", "space", "pada" }),
            ("Cancel", new[] { "escape", "padb" }),
        };

        /// <summary>A key's name in one spelling, the same as the Logic graph's.</summary>
        internal static string Key(string name)
        {
            string k = new string((name ?? "").Where(c => !char.IsWhiteSpace(c)).ToArray()).ToLowerInvariant();
            if (k.StartsWith("keycode.")) k = k.Substring(8);
            if (k.StartsWith("alpha") && k.Length == 6) return k.Substring(5);
            if (k.StartsWith("joystickbutton") && int.TryParse(k.Substring(14), out int i) && i >= 0 && i < 10) return PadButtons[i];
            switch (k)
            {
                case "return": case "keypadenter": return "enter";
                case "uparrow": case "arrowup": return "up";
                case "downarrow": case "arrowdown": return "down";
                case "leftarrow": case "arrowleft": return "left";
                case "rightarrow": case "arrowright": return "right";
                case "leftshift": case "rightshift": return "shift";
                case "leftcontrol": case "rightcontrol": case "ctrl": return "control";
                case "leftalt": case "rightalt": return "alt";
                case "esc": return "escape";
                case "mouseleft": return "mouse0";
                case "mouseright": return "mouse1";
                case "mousemiddle": return "mouse2";
                default: return k;
            }
        }

        // The game's own controls, as Input Manager entries: a name, its keys and its negative keys.
        static List<(string name, string[] keys, string[] negative)> own = new List<(string, string[], string[])>();
        static readonly Dictionary<string, float> ownAxes = new Dictionary<string, float>();

        internal static void SetControls(List<(string, string[], string[])> controls)
        {
            own = controls;
            ownAxes.Clear();
        }

        static (string name, string[] keys, string[] negative)? Own(string name)
        {
            foreach (var c in own)
                if (Axis(c.name) == Axis(name)) return c;
            return null;
        }

        internal static void SetPad(float[] pad)
        {
            leftStick = new Vector2(pad[0], pad[1]);
            rightStick = new Vector2(pad[2], pad[3]);
            leftTrigger = pad[4];
            rightTrigger = pad[5];
        }

        /// <summary>Once a frame has seen them, keys that went down or up and the mouse's movement are forgotten.</summary>
        internal static void ClearEdges()
        {
            down.Clear();
            up.Clear();
            delta = default;
            wheel = 0f;
        }

        internal static void BeginStep(IEnumerable<(bool pressed, string key)> changes, Vector2? at, Vector2 moved, float notches)
        {
            down.Clear();
            up.Clear();
            foreach (var (pressed, name) in changes)
            {
                string k = Key(name);
                if (pressed) { down.Add(k); held.Add(k); }
                else { up.Add(k); held.Remove(k); }
            }
            if (at.HasValue) position = at.Value;
            delta = moved;
            wheel = notches;
            // Only the keys ease; a stick is read as it is.
            horizontal = Ease(horizontal, Keys("d", "right", "a", "left"));
            vertical = Ease(vertical, Keys("w", "up", "s", "down"));
            foreach (var c in own.Where(c => c.negative.Length > 0))
            {
                ownAxes.TryGetValue(Axis(c.name), out var v);
                ownAxes[Axis(c.name)] = Ease(v, GetAxisRaw(c.name));
            }
        }

        // Unity's Input Manager: 3 units a second toward the keys and back, and 0 at once when turned round.
        static float Ease(float value, float target)
        {
            // Worked out in float at run time, as the Logic graph does, so both give the same digits.
            float speed = AxisSpeed * StepSeconds;
            if (target != 0f && value != 0f && Math.Sign(value) != Math.Sign(target)) value = 0f;
            return Mathf.MoveTowards(value, target, speed);
        }

        public static bool GetKey(string name) => held.Contains(Key(name));
        public static bool GetKey(KeyCode key) => GetKey(key.ToString());
        public static bool GetKeyDown(string name) => down.Contains(Key(name));
        public static bool GetKeyDown(KeyCode key) => GetKeyDown(key.ToString());
        public static bool GetKeyUp(string name) => up.Contains(Key(name));
        public static bool GetKeyUp(KeyCode key) => GetKeyUp(key.ToString());

        /// <summary>0 is the left button, 1 the right, 2 the middle.</summary>
        public static bool GetMouseButton(int button) => GetKey("mouse" + button);
        public static bool GetMouseButtonDown(int button) => GetKeyDown("mouse" + button);
        public static bool GetMouseButtonUp(int button) => GetKeyUp("mouse" + button);

        /// <summary>Pixels from the bottom left of the game view.</summary>
        public static Vector2 mousePosition => position;
        /// <summary>Pixels the mouse moved this step, up and right positive.</summary>
        public static Vector2 mousePositionDelta => delta;
        public static Vector2 mouseScrollDelta => new Vector2(0f, wheel);

        static string Axis(string name) => new string((name ?? "").Where(c => !char.IsWhiteSpace(c)).ToArray()).ToLowerInvariant();

        static float Keys(string plusA, string plusB, string minusA, string minusB) =>
            (held.Contains(plusA) || held.Contains(plusB) ? 1f : 0f) - (held.Contains(minusA) || held.Contains(minusB) ? 1f : 0f);

        public static float GetAxisRaw(string name)
        {
            var c = Own(name);
            if (c.HasValue && c.Value.negative.Length > 0)
                return (c.Value.keys.Any(k => held.Contains(Key(k))) ? 1f : 0f) - (c.Value.negative.Any(k => held.Contains(Key(k))) ? 1f : 0f);
            switch (Axis(name))
            {
                case "horizontal": return Larger(Keys("d", "right", "a", "left"), Dead(leftStick.x));
                case "vertical": return Larger(Keys("w", "up", "s", "down"), Dead(leftStick.y));
                case "padleftx": return Dead(leftStick.x);
                case "padlefty": return Dead(leftStick.y);
                case "padrightx": return Dead(rightStick.x);
                case "padrighty": return Dead(rightStick.y);
                case "padlefttrigger": return Math.Clamp(leftTrigger, 0f, 1f);
                case "padrighttrigger": return Math.Clamp(rightTrigger, 0f, 1f);
                case "mousex": return delta.x * 0.1f;
                case "mousey": return delta.y * 0.1f;
                case "mousescrollwheel": return wheel * 0.1f;
                default: throw new ArgumentException($"Input Axis {name} is not setup.");
            }
        }

        public static float GetAxis(string name)
        {
            if (ownAxes.TryGetValue(Axis(name), out var eased)) return eased;
            switch (Axis(name))
            {
                case "horizontal": return Larger(horizontal, Dead(leftStick.x));
                case "vertical": return Larger(vertical, Dead(leftStick.y));
                default: return GetAxisRaw(name);
            }
        }

        static string[] ButtonKeys(string name)
        {
            var c = Own(name);
            if (c.HasValue) return c.Value.keys.Select(Key).ToArray();
            foreach (var (b, keys) in Buttons)
                if (string.Equals(b, name?.Trim(), StringComparison.OrdinalIgnoreCase)) return keys;
            throw new ArgumentException($"Input Button {name} is not setup.");
        }

        public static bool GetButton(string name) => ButtonKeys(name).Any(held.Contains);
        public static bool GetButtonDown(string name) => ButtonKeys(name).Any(down.Contains);
        public static bool GetButtonUp(string name) => !GetButton(name) && ButtonKeys(name).Any(up.Contains);
    }

    public sealed class Thing : IEquatable<Thing>
    {
        public readonly ulong Id;
        internal Thing(ulong id) { Id = id; }

        /// <summary>Where the thing is now.</summary>
        public Position Position => Host.PositionOf(Id);

        /// <summary>Its physics body: velocity, spin, forces and gravity, as Unity's GetComponent&lt;Rigidbody&gt;().</summary>
        public Rigidbody Rigidbody => new Rigidbody(Id);

        /// <summary>Which layer it is on, 0 to 31, as Unity's gameObject.layer. The player is on Default (0).</summary>
        public int layer
        {
            get => Host.Layer(Id);
            set => Host.SetLayer(Id, value);
        }

        /// <summary>
        /// The behaviour of this class on the thing, to read or set its public fields and call its public
        /// methods: <c>other.Get&lt;Enemy&gt;().health -= 10;</c>. Null when the thing has none, as Unity's
        /// GetComponent.
        /// </summary>
        public T Get<T>() where T : Behaviour => Host.Get<T>(Id);

        /// <summary>
        /// Sends a message to this thing's behaviours only, with a number. Their
        /// <c>WhenMessageArrives(string message, float value)</c> runs on the next step.
        /// </summary>
        public void SendMessage(string message, float value = 0f) => Host.MessageTo(Id, message, value);

        public bool Equals(Thing o) => o is not null && o.Id == Id;
        public override bool Equals(object obj) => obj is Thing t && Equals(t);
        public override int GetHashCode() => Id.GetHashCode();
        public static bool operator ==(Thing a, Thing b) => a is null ? b is null : a.Equals(b);
        public static bool operator !=(Thing a, Thing b) => !(a == b);
        public override string ToString() => Host.IsPlayerId(Id) ? "the player" : $"thing {Id}";
    }

    /// <summary>A value shown in the Inspector and changed there, like a box's value.</summary>
    [AttributeUsage(AttributeTargets.Field)]
    public sealed class TweakAttribute : Attribute { }

    /// <summary>A method other rules can use, like a box. (Graph nodes for these come later.)</summary>
    [AttributeUsage(AttributeTargets.Method)]
    public sealed class ActionAttribute : Attribute { }

    /// <summary>
    /// Named numbers that last while playing. A new one is 0. Older rules use these; a field
    /// (<c>public float score;</c>) is the C# way, and Menus and HUD screens read public fields too.
    /// </summary>
    public sealed class Variables
    {
        readonly Dictionary<string, float> values = new Dictionary<string, float>();
        readonly HashSet<string> changed = new HashSet<string>();

        public float this[string name]
        {
            get => values.TryGetValue(name ?? "", out var v) ? v : 0f;
            set
            {
                values[name ?? ""] = value;
                changed.Add(name ?? "");
            }
        }

        /// <summary>A screen's slider or toggle set this; it isn't sent back.</summary>
        internal void SetFromScreen(string name, float value)
        {
            foreach (var key in values.Keys.Where(k => string.Equals(k, name, StringComparison.OrdinalIgnoreCase)).ToList())
                values[key] = value;
            if (!values.Keys.Any(k => string.Equals(k, name, StringComparison.OrdinalIgnoreCase)))
                values[name] = value;
        }

        /// <summary>The variables set since the last call, so screens can show them.</summary>
        internal List<(string, float)> TakeChanged()
        {
            var list = changed.Select(n => (n, values[n])).ToList();
            changed.Clear();
            return list;
        }
    }

    /// <summary>
    /// Game rules written in C#. Make a class that inherits this and add the methods you
    /// need, with the same names as the When boxes: WhenPlayStarts(), EveryStep(float seconds),
    /// EveryFrame(float seconds) (Unity's Update), AfterEveryStep(float seconds) (LateUpdate),
    /// WhenKeyPressed(string key), WhenKeyReleased(string key), WhenSomethingEnters(Thing other),
    /// WhenSomethingLeaves(Thing other), WhenSomethingTouches(Thing other, Touch touch) (or just
    /// Thing other), WhenSomethingStopsTouching(Thing other),
    /// WhenMade() (Awake), WhenShown(), WhenHidden(), WhenDestroyed() (OnEnable, OnDisable, OnDestroy),
    /// WhenTimerEnds(string timer), WhenMessageArrives(string message) and
    /// WhenButtonPressed(string button). Phones have their own, listed in Phones.cs.
    /// </summary>
    public abstract partial class Behaviour
    {
        internal ulong? me;
        internal readonly Dictionary<string, ulong> timers = new Dictionary<string, ulong>();
        /// <summary>Repeating timers' steps between ends, by name.</summary>
        internal readonly Dictionary<string, ulong> repeats = new Dictionary<string, ulong>();

        /// <summary>Off, these rules start nothing but WhenShown, WhenHidden and WhenDestroyed, as Unity's enabled. Waiting methods carry on.</summary>
        public bool enabled = true;
        /// <summary>Public field values last sent to the screens, so only changes are sent.</summary>
        internal readonly Dictionary<string, float> shownFields = new Dictionary<string, float>();

        /// <summary>The thing this behaviour is on, or null for the whole scene's rules.</summary>
        public Thing Me => me.HasValue ? new Thing(me.Value) : null;
        /// <summary>The one who is playing.</summary>
        public Thing Player => new Thing(Host.PlayerId);
        public Variables Vars { get; } = new Variables();
        public float SecondsPlayed => Host.Step * Host.StepSeconds;

        /// <summary>This thing's position (moves it when set).</summary>
        public Position Position
        {
            get => Me is null ? default : PositionOf(Me);
            set { if (Me is not null) SetPosition(Me, value); }
        }

        public Position PositionOf(Thing thing) => thing is null ? default : Host.PositionOf(thing.Id);
        public float Distance(Position a, Position b) => (a - b).Length;
        public bool IsPlayer(Thing thing) => thing is not null && Host.IsPlayerId(thing.Id);

        public void MoveBy(Thing thing, Position by) => SetPosition(thing, PositionOf(Need(thing, "move")) + by);

        public void SetPosition(Thing thing, Position to)
        {
            Need(thing, "move");
            if (Host.IsPlayerId(thing.Id)) throw new InvalidOperationException("Game rules can't move the player yet.");
            Host.Set(thing.Id, to);
        }

        public void Push(Thing thing, Position direction, float strength)
        {
            Need(thing, "push");
            float len = direction.Length;
            var d = len > 0f ? direction * (1f / len) : default;
            Host.Command("push", thing.Id, d * strength);
        }

        /// <summary>Which way a thing faces now.</summary>
        public Rotation RotationOf(Thing thing) => Host.RotationOf(Need(thing, "find which way it faces for").Id);

        /// <summary>Turns the thing to face this way.</summary>
        public void SetRotation(Thing thing, Rotation to) => Host.SetRotation(Turnable(thing, "turn"), to);

        /// <summary>Turns the thing by these degrees around its own X, Y and Z, as Unity's transform.Rotate.</summary>
        public void Turn(Thing thing, float x, float y, float z)
        {
            ulong id = Turnable(thing, "turn");
            Host.SetRotation(id, Host.RotationOf(id) * Rotation.Euler(x, y, z));
        }

        /// <summary>Turns the thing so its front faces the position, staying upright.</summary>
        public void LookAt(Thing thing, Position target)
        {
            ulong id = Turnable(thing, "turn");
            var d = target - Host.PositionOf(id);
            if (d.X * d.X + d.Y * d.Y + d.Z * d.Z > 1E-12f) Host.SetRotation(id, Rotation.LookRotation(d));
        }

        /// <summary>Makes the thing this many times the size of its model.</summary>
        public void SetSize(Thing thing, float size)
        {
            ulong id = Turnable(thing, "resize");
            if (!(size >= 0f) || float.IsInfinity(size))
                throw new ArgumentOutOfRangeException(nameof(size), $"A size of {size} can't be used. Use 0 or more: 1 is the model's own size.");
            Host.SetSize(id, size);
        }

        public float SizeOf(Thing thing) => Host.SizeOf(Need(thing, "find the size of").Id);
        public string NameOf(Thing thing) => thing is null ? "" : Host.NameOf(thing.Id);
        public Position ForwardOf(Thing thing) => RotationOf(thing) * new Position(0f, 0f, -1f);
        public Position RightOf(Thing thing) => RotationOf(thing) * new Position(1f, 0f, 0f);
        public Position UpOf(Thing thing) => RotationOf(thing) * new Position(0f, 1f, 0f);

        /// <summary>Every thing that is a copy of the object or model with this name.</summary>
        public List<Thing> FindAll(string name) => Host.Named(name).Select(id => new Thing(id)).ToList();

        /// <summary>The thing with this name, or else the first copy of the object with this name; null for none.</summary>
        public Thing Find(string name) => Host.Find(name) is ulong id ? new Thing(id) : null;

        /// <summary>
        /// Makes a copy of the thing at this position and rotation, as Unity's Instantiate: it has the
        /// thing's size, physics and behaviours, with their fields as they are now. Things attached to it
        /// are copied too. Its WhenPlayStarts runs at the start of the next step.
        /// </summary>
        public Thing Instantiate(Thing original, Position position, Rotation rotation) =>
            new Thing(Host.Copy(Copyable(original), position, rotation));

        /// <summary>A copy of the thing where it is, facing the same way.</summary>
        public Thing Instantiate(Thing original)
        {
            ulong id = Copyable(original);
            return new Thing(Host.Copy(id, Host.PositionOf(id), Host.RotationOf(id)));
        }

        /// <summary>
        /// Attaches the thing to parent, keeping where it is: it then goes where parent goes and turns as
        /// it turns, and physics doesn't push it. Unity's transform.SetParent(parent). A null parent lets go.
        /// </summary>
        public void AttachTo(Thing thing, Thing parent)
        {
            Need(thing, "attach");
            if (Host.IsPlayerId(thing.Id)) throw new InvalidOperationException("Game rules can't attach the player.");
            Host.Attach(thing.Id, parent?.Id);
        }

        /// <summary>Takes the thing off what it is attached to: Unity's transform.SetParent(null).</summary>
        public void Detach(Thing thing) => Host.Attach(Need(thing, "let go of").Id, null);

        /// <summary>What the thing is attached to, or null: Unity's transform.parent.</summary>
        public Thing ParentOf(Thing thing) =>
            thing is not null && Host.ParentOf(thing.Id) is ulong p ? new Thing(p) : null;

        public void ShowText(string text) => Host.Text(text ?? "");
        public void SendMessage(string message) => Host.Message(message ?? "");
        public void StartTimer(string timer, float seconds)
        {
            repeats.Remove(timer ?? "");
            timers[timer ?? ""] = Host.Step + Host.StepsFor(seconds);
        }

        /// <summary>WhenTimerEnds(timer) after first seconds, then every every seconds, as Unity's InvokeRepeating.</summary>
        public void StartRepeatingTimer(string timer, float first, float every)
        {
            repeats[timer ?? ""] = Host.StepsFor(every);
            timers[timer ?? ""] = Host.Step + Host.StepsFor(first);
        }

        /// <summary>Stops a timer, repeating or not, as Unity's CancelInvoke.</summary>
        public void StopTimer(string timer)
        {
            repeats.Remove(timer ?? "");
            timers.Remove(timer ?? "");
        }

        /// <summary>Stops every method of these rules that is waiting at a Wait or WaitUntil, as Unity's StopAllCoroutines.</summary>
        public void StopAllCoroutines() => Host.StopWaiting(this);

        /// <summary>Wait until this is true, checking once a step: <c>await WaitUntil(() => doorOpen);</c></summary>
        public UntilWait WaitUntil(Func<bool> until) => new UntilWait(until);
        public void StopPlay() => Host.Stop();
        /// <summary>Plays the scene's effect at the thing, moved by offset, and following it, as ParticleSystem.Play.</summary>
        public void PlayEffect(string effect, Thing thing, Position offset)
        {
            Need(thing, "play an effect on");
            Host.Effect(effect ?? "", thing.Id, offset, false);
        }
        /// <summary>Stops the effects on the thing, as ParticleSystem.Stop.</summary>
        public void StopEffects(Thing thing)
        {
            Need(thing, "stop the effects on");
            Host.Effect("", thing.Id, default, true);
        }
        /// <summary>Tints the thing with a colour, as renderer.material.color: white shows it as made.</summary>
        public void SetColor(Thing thing, Color color)
        {
            Need(thing, "colour");
            if (Host.IsPlayerId(thing.Id)) throw new InvalidOperationException("The player can't be coloured.");
            Host.Colour(thing.Id, color);
        }
        /// <summary>The sunlight's colour, as RenderSettings.sun.color.</summary>
        public void SetSunColor(Color color) => Host.SunColour(color);
        /// <summary>The sunlight's brightness, as RenderSettings.sun.intensity: 1 as the weather has it.</summary>
        public void SetSunBrightness(float brightness) => Host.SunBrightness(Math.Max(0f, brightness));
        /// <summary>Takes the thing out of the game for good, as Unity's <c>Destroy(gameObject)</c>. Stop brings it back.</summary>
        public void Destroy(Thing thing)
        {
            Need(thing, "destroy");
            if (Host.IsPlayerId(thing.Id)) throw new InvalidOperationException("The player can't be destroyed.");
            Host.Destroy(thing.Id);
        }

        /// <summary><c>false</c> hides the thing (not drawn, bumps nothing, its rules wait); <c>true</c> brings it back, as Unity's <c>SetActive</c>.</summary>
        public void SetActive(Thing thing, bool on)
        {
            Need(thing, on ? "show" : "hide");
            if (Host.IsPlayerId(thing.Id)) throw new InvalidOperationException(on ? "The player can't be shown." : "The player can't be hidden.");
            Host.SetActive(thing.Id, on);
        }

        /// <summary>Plays the scene's sound with this name once, from where this thing is.</summary>
        public void PlaySound(string sound) => Host.Sound(sound ?? "", me);
        /// <summary>Plays the sound over and over until StopSound, as an AudioSource with loop on.</summary>
        public void PlaySoundLooping(string sound) => Host.SoundDo(sound ?? "", me, "loop", 1f);
        /// <summary>Stops the sound from this thing, as AudioSource.Stop; "" stops every sound from it.</summary>
        public void StopSound(string sound) => Host.SoundDo(sound ?? "", me, "stop", 1f);
        /// <summary>0 silent to 1 full, as AudioSource.volume.</summary>
        public void SetSoundVolume(string sound, float volume) => Host.SoundDo(sound ?? "", me, "volume", volume);
        /// <summary>1 as recorded, 2 an octave higher and twice as fast, as AudioSource.pitch.</summary>
        public void SetSoundPitch(string sound, float pitch) => Host.SoundDo(sound ?? "", me, "pitch", pitch);
        /// <summary>True while the sound plays from this thing, as AudioSource.isPlaying.</summary>
        public bool IsSoundPlaying(string sound) => Host.SoundPlaying(sound ?? "", me);
        /// <summary>Plays the character's clip from its start over its walking, as Animator.Play.</summary>
        public void PlayClip(string clip) => Host.Animation("play", clip ?? "", 0f);
        /// <summary>Blends into the character's clip over seconds, as Animator.CrossFade.</summary>
        public void CrossFadeClip(string clip, float seconds) => Host.Animation("play", clip ?? "", Math.Max(0f, seconds));
        /// <summary>Blends the character from its clip back to its walking.</summary>
        public void StopClip() => Host.Animation("stop", "", 0f);
        /// <summary>How fast the clip over the walking plays, 1 as made.</summary>
        public void SetClipSpeed(float speed) => Host.Animation("speed", "", Math.Max(0f, speed));
        /// <summary>True while the character plays this clip.</summary>
        public bool IsClipPlaying(string clip) => string.Equals(Host.ClipPlaying, (clip ?? "").Trim(), StringComparison.OrdinalIgnoreCase);

        /// <summary>Shows the screen with this name from Menus and HUD, on top of the others.</summary>
        public void ShowScreen(string screen) => Host.Screen("show_screen", screen ?? "");
        /// <summary>Hides the screen with this name from Menus and HUD.</summary>
        public void HideScreen(string screen) => Host.Screen("hide_screen", screen ?? "");

        /// <summary>The same game picks the same numbers each time.</summary>
        public float Random(float from, float to) => from + (to - from) * Host.NextRandom();

        /// <summary>Wait this many seconds, then carry on: <c>await Wait(2f);</c> in an <c>async void</c> method.</summary>
        public StepWait Wait(float seconds) => new StepWait(Host.Step + Host.StepsFor(seconds));

        public static float MoveTowards(float from, float to, float most) =>
            MathF.Abs(to - from) <= most ? to : from + MathF.Sign(to - from) * most;

        static ulong Turnable(Thing thing, string what)
        {
            Need(thing, what);
            if (Host.IsPlayerId(thing.Id)) throw new InvalidOperationException($"Game rules can't {what} the player yet.");
            return thing.Id;
        }

        static ulong Copyable(Thing thing)
        {
            Need(thing, "copy");
            if (Host.IsPlayerId(thing.Id)) throw new InvalidOperationException("Game rules can't copy the player.");
            return thing.Id;
        }

        static Thing Need(Thing thing, string what) =>
            thing ?? throw new InvalidOperationException($"There is no thing to {what}. Put this behaviour on a thing, or pass one in.");
    }

    /// <summary>What <c>WaitUntil</c> gives back, for <c>await</c>.</summary>
    public readonly struct UntilWait
    {
        readonly Func<bool> until;
        internal UntilWait(Func<bool> until) { this.until = until; }
        public Awaiter GetAwaiter() => new Awaiter(until);

        public readonly struct Awaiter : INotifyCompletion
        {
            readonly Func<bool> until;
            internal Awaiter(Func<bool> until) { this.until = until; }
            public bool IsCompleted => until();
            public void OnCompleted(Action carryOn)
            {
                var check = until;
                void Again()
                {
                    if (check()) carryOn();
                    else Host.Later(Host.Step + 1, Again);
                }
                Host.Later(Host.Step + 1, Again);
            }
            public void GetResult() { }
        }
    }

    /// <summary>What <c>Wait</c> gives back, for <c>await</c>.</summary>
    public readonly struct StepWait
    {
        readonly ulong wake;
        internal StepWait(ulong wake) { this.wake = wake; }
        public Awaiter GetAwaiter() => new Awaiter(wake);

        public readonly struct Awaiter : INotifyCompletion
        {
            readonly ulong wake;
            internal Awaiter(ulong wake) { this.wake = wake; }
            public bool IsCompleted => Host.Step >= wake;
            public void OnCompleted(Action carryOn) => Host.Later(wake, carryOn);
            public void GetResult() { }
        }
    }
}
