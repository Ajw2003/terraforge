// Runs C# behaviours for TerraForge's Play mode, in a program of its own, so a
// broken script can never take TerraForge down. TerraForge starts it, then
// sends one line of JSON for each fixed step and reads back one line of what
// the scripts did. The lines are described in docs/CSHARP.md. MIT licence.

using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.Linq;
using System.Reflection;
using System.Text;
using System.Text.Json;
using System.Threading;

namespace TerraForge
{
    internal static partial class Host
    {
        internal const float StepSeconds = 1f / 60f;
        internal static ulong Step;
        internal static ulong PlayerId;

        static readonly Dictionary<ulong, Position> positions = new Dictionary<ulong, Position>();
        static readonly Dictionary<ulong, Rotation> rotations = new Dictionary<ulong, Rotation>();
        static readonly Dictionary<ulong, float> sizes = new Dictionary<ulong, float>();
        /// <summary>Every thing's name and what it is a copy of, in the order they were placed.</summary>
        static readonly List<(ulong id, string name, string kind)> names = new List<(ulong, string, string)>();
        static Position playerPosition;
        static float playerYaw;
        static readonly List<Behaviour> running = new List<Behaviour>();
        static readonly List<(ulong wake, Action carryOn, Behaviour owner)> later = new List<(ulong, Action, Behaviour)>();
        static readonly List<Action<Utf8JsonWriter>> commands = new List<Action<Utf8JsonWriter>>();
        static readonly HostContext context = new HostContext();
        static readonly Dictionary<(Type, string), MethodInfo> methods = new Dictionary<(Type, string), MethodInfo>();
        static Behaviour current;
        static ulong seed = 0x9E3779B97F4A7C15;

        internal static ulong StepsFor(float seconds) => Math.Max(1UL, (ulong)MathF.Round(Math.Max(0f, seconds) / StepSeconds));
        internal static bool IsPlayerId(ulong id) => id == PlayerId;

        internal static Position PositionOf(ulong id)
        {
            if (id == PlayerId) return playerPosition;
            return positions.TryGetValue(id, out var p) ? p : default;
        }

        internal static void Set(ulong id, Position to)
        {
            positions[id] = to;
            Command("set", id, to);
        }

        /// <summary>Which way a thing faces; the player faces the way it looks.</summary>
        internal static Rotation RotationOf(ulong id)
        {
            if (id == PlayerId) return Rotation.Euler(0f, playerYaw * (180f / MathF.PI), 0f);
            return rotations.TryGetValue(id, out var r) ? r : Rotation.Identity;
        }

        internal static void SetRotation(ulong id, Rotation to)
        {
            to = to.Normalized;
            rotations[id] = to;
            commands.Add(w =>
            {
                w.WriteStartArray("turn");
                w.WriteNumberValue(id);
                w.WriteNumberValue(to.X);
                w.WriteNumberValue(to.Y);
                w.WriteNumberValue(to.Z);
                w.WriteNumberValue(to.W);
                w.WriteEndArray();
            });
        }

        internal static float SizeOf(ulong id) =>
            id == PlayerId ? 1f : sizes.TryGetValue(id, out var s) ? s : 1f;

        internal static void SetSize(ulong id, float size)
        {
            sizes[id] = size;
            commands.Add(w =>
            {
                w.WriteStartArray("size");
                w.WriteNumberValue(id);
                w.WriteNumberValue(size);
                w.WriteEndArray();
            });
        }

        internal static string NameOf(ulong id)
        {
            if (id == PlayerId) return "the player";
            foreach (var n in names) if (n.id == id) return n.name;
            return "";
        }

        /// <summary>Every thing that is a copy of the object with this name, as the FindAll box.</summary>
        internal static IEnumerable<ulong> Named(string kind)
        {
            kind = (kind ?? "").Trim();
            return names.Where(n => string.Equals(n.kind.Trim(), kind, StringComparison.OrdinalIgnoreCase)).Select(n => n.id);
        }

        /// <summary>The thing with this name, or else the first copy of the object with this name.</summary>
        internal static ulong? Find(string name)
        {
            name = (name ?? "").Trim();
            foreach (var n in names)
                if (string.Equals(n.name.Trim(), name, StringComparison.OrdinalIgnoreCase)) return n.id;
            foreach (var id in Named(name)) return id;
            return null;
        }

        /// <summary>A thing's place, facing and size, from a line's [id, x, y, z, qx, qy, qz, qw, size, ...].</summary>
        static void ReadThing(JsonElement t)
        {
            ulong id = t[0].GetUInt64();
            positions[id] = Pos(t, 1);
            int n = t.GetArrayLength();
            if (n >= 8) rotations[id] = new Rotation(t[4].GetSingle(), t[5].GetSingle(), t[6].GetSingle(), t[7].GetSingle());
            if (n >= 9) sizes[id] = t[8].GetSingle();
            if (n >= 11) names.Add((id, t[9].GetString() ?? "", t[10].GetString() ?? ""));
        }

        internal static void Command(string what, ulong id, Position p) => commands.Add(w =>
        {
            w.WriteStartArray(what);
            w.WriteNumberValue(id);
            w.WriteNumberValue(p.X);
            w.WriteNumberValue(p.Y);
            w.WriteNumberValue(p.Z);
            w.WriteEndArray();
        });

        internal static void Text(string text) => commands.Add(w => w.WriteString("text", text));
        internal static void Message(string message) => commands.Add(w => w.WriteString("message", message));
        internal static void Stop() => commands.Add(w => w.WriteBoolean("stop", true));
        internal static void Screen(string what, string name) => commands.Add(w => w.WriteString(what, name));
        /// <summary>A name with only its letters and digits, lower case, as screens match names.</summary>
        static string NameKey(string name) =>
            new string((name ?? "").Where(char.IsLetterOrDigit).Select(char.ToLowerInvariant).ToArray());

        static float? AsNumber(object v) => v switch
        {
            float f => f,
            int i => i,
            double d => (float)d,
            bool b => b ? 1f : 0f,
            _ => null,
        };

        /// <summary>A behaviour's public number and bool fields that changed, sent to the screens.</summary>
        static void SendPublicFields(Behaviour b)
        {
            foreach (var f in b.GetType().GetFields(BindingFlags.Instance | BindingFlags.Public))
            {
                if (AsNumber(f.GetValue(b)) is not float v) continue;
                if (b.shownFields.TryGetValue(f.Name, out var old) && old.Equals(v)) continue;
                b.shownFields[f.Name] = v;
                Value(f.Name, v);
            }
        }

        /// <summary>A screen's slider or toggle sets the public fields of that name.</summary>
        static void SetFieldsFromScreen(Behaviour b, string name, float value)
        {
            foreach (var f in b.GetType().GetFields(BindingFlags.Instance | BindingFlags.Public))
            {
                if (f.IsInitOnly || NameKey(f.Name) != NameKey(name)) continue;
                object v = f.FieldType == typeof(float) ? value
                    : f.FieldType == typeof(int) ? (int)value
                    : f.FieldType == typeof(double) ? (double)value
                    : f.FieldType == typeof(bool) ? value != 0f
                    : null;
                if (v == null) continue;
                f.SetValue(b, v);
                b.shownFields[f.Name] = value;
            }
        }

        static void Value(string name, float value) => commands.Add(w =>
        {
            w.WriteStartArray("value");
            w.WriteStringValue(name);
            w.WriteNumberValue(value);
            w.WriteEndArray();
        });

        internal static float NextRandom()
        {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            return (seed >> 40) / (float)(1UL << 24);
        }

        internal static void Later(ulong wake, Action carryOn) => later.Add((wake, carryOn, current));

        public static int Main(string[] args)
        {
            Console.InputEncoding = Encoding.UTF8;
            Console.OutputEncoding = Encoding.UTF8;
            SynchronizationContext.SetSynchronizationContext(context);
            // TerraForge reads this program's output one line per step, so
            // anything a script prints goes to the other output instead.
            var lines = new StreamWriter(Console.OpenStandardOutput(), new UTF8Encoding(false)) { AutoFlush = false };
            Console.SetOut(Console.Error);
            if (args.Contains("--describe"))
            {
                lines.WriteLine(Describe());
                lines.Flush();
                return 0;
            }
            string line;
            while ((line = Console.In.ReadLine()) != null)
            {
                string reply;
                try
                {
                    using var doc = JsonDocument.Parse(line);
                    var root = doc.RootElement;
                    if (root.TryGetProperty("start", out var start)) reply = Start(start);
                    else if (root.TryGetProperty("step", out var step)) reply = RunStep(step);
                    else if (root.TryGetProperty("quit", out _)) return 0;
                    else reply = Error(null, "TerraForge sent a line this script host doesn't know.", null, null);
                }
                catch (Exception e)
                {
                    reply = Error(current, e.Message, null, null);
                }
                lines.WriteLine(reply);
                lines.Flush();
            }
            return 0;
        }

        static IEnumerable<Type> Kinds() => Assembly.GetExecutingAssembly().GetTypes()
            .Where(t => t.IsSubclassOf(typeof(Behaviour)) && !t.IsAbstract);

        static string Start(JsonElement start)
        {
            PlayerId = start.GetProperty("player").GetUInt64();
            foreach (var t in start.GetProperty("things").EnumerateArray()) ReadThing(t);
            var kinds = Kinds().ToDictionary(t => t.Name);
            foreach (var b in start.GetProperty("behaviours").EnumerateArray())
            {
                string name = b.GetProperty("class").GetString();
                if (!kinds.TryGetValue(name, out var type))
                {
                    return Error(null, $"There is no class {name} that inherits Behaviour. Check the class line: public class {name} : Behaviour", null, null);
                }
                var made = (Behaviour)Activator.CreateInstance(type);
                if (b.TryGetProperty("me", out var me) && me.ValueKind == JsonValueKind.Number) made.me = me.GetUInt64();
                if (b.TryGetProperty("tweaks", out var tweaks))
                {
                    foreach (var tw in tweaks.EnumerateObject()) SetTweak(made, tw.Name, tw.Value);
                }
                running.Add(made);
            }
            return "{\"ok\":true}";
        }

        static void SetTweak(Behaviour b, string name, JsonElement v)
        {
            var f = b.GetType().GetField(name, BindingFlags.Instance | BindingFlags.Public | BindingFlags.NonPublic);
            if (f == null || f.GetCustomAttribute<TweakAttribute>() == null) return;
            object value = f.FieldType == typeof(float) ? (object)(float)v.GetDouble()
                : f.FieldType == typeof(int) ? (object)(int)Math.Round(v.GetDouble())
                : f.FieldType == typeof(bool) ? (object)(v.ValueKind == JsonValueKind.True || (v.ValueKind == JsonValueKind.Number && v.GetDouble() != 0))
                : f.FieldType == typeof(string) ? v.ToString()
                : null;
            if (value != null) f.SetValue(b, value);
        }

        static string RunStep(JsonElement step)
        {
            Step = step.GetProperty("n").GetUInt64();
            playerPosition = Pos(step.GetProperty("player"), 0);
            if (step.TryGetProperty("yaw", out var yaw)) playerYaw = yaw.GetSingle();
            foreach (var t in step.GetProperty("moved").EnumerateArray()) ReadThing(t);
            ReadPhones(step);
            commands.Clear();
            try
            {
                // Waiting methods carry on first, in the order they waited.
                var ready = later.Where(l => l.wake <= Step).ToList();
                later.RemoveAll(l => l.wake <= Step);
                foreach (var (_, carryOn, owner) in ready) Run(owner, carryOn);

                if (step.TryGetProperty("values", out var values))
                {
                    foreach (var v in values.EnumerateArray())
                        foreach (var b in running)
                        {
                            b.Vars.SetFromScreen(v[0].GetString(), v[1].GetSingle());
                            SetFieldsFromScreen(b, v[0].GetString(), v[1].GetSingle());
                        }
                }
                bool first = step.TryGetProperty("first", out var f) && f.GetBoolean();
                foreach (var b in running)
                {
                    if (first) Call(b, "WhenPlayStarts");
                }
                foreach (var e in step.GetProperty("events").EnumerateArray())
                {
                    string kind = e.GetProperty("kind").GetString();
                    ulong me = e.GetProperty("me").GetUInt64();
                    Thing other = e.TryGetProperty("other", out var o) && o.ValueKind == JsonValueKind.Number ? new Thing(o.GetUInt64()) : null;
                    string method = kind switch { "enters" => "WhenSomethingEnters", "leaves" => "WhenSomethingLeaves", _ => "WhenSomethingTouches" };
                    foreach (var b in running.Where(b => b.me == me)) Call(b, method, other);
                }
                foreach (var k in step.GetProperty("keys").EnumerateArray())
                {
                    string method = k[0].GetString() == "down" ? "WhenKeyPressed" : "WhenKeyReleased";
                    foreach (var b in running) Call(b, method, k[1].GetString());
                }
                foreach (var b in running)
                {
                    var ended = b.timers.Where(t => t.Value <= Step).Select(t => t.Key).ToList();
                    foreach (var name in ended)
                    {
                        b.timers.Remove(name);
                        Call(b, "WhenTimerEnds", name);
                    }
                }
                foreach (var m in step.GetProperty("messages").EnumerateArray())
                {
                    foreach (var b in running) Call(b, "WhenMessageArrives", m.GetString());
                }
                if (step.TryGetProperty("buttons", out var buttons))
                {
                    foreach (var pressed in buttons.EnumerateArray())
                        foreach (var b in running) Call(b, "WhenButtonPressed", pressed.GetString());
                }
                RunPhoneEvents();
                foreach (var b in running) Call(b, "EveryStep", StepSeconds);
                foreach (var b in running)
                {
                    foreach (var (name, value) in b.Vars.TakeChanged()) Value(name, value);
                    SendPublicFields(b);
                }
            }
            catch (ScriptFailed failed)
            {
                return failed.Reply;
            }
            using var ms = new MemoryStream();
            using (var w = new Utf8JsonWriter(ms))
            {
                w.WriteStartObject();
                w.WriteStartArray("commands");
                foreach (var c in commands)
                {
                    w.WriteStartObject();
                    c(w);
                    w.WriteEndObject();
                }
                w.WriteEndArray();
                w.WriteEndObject();
            }
            return Encoding.UTF8.GetString(ms.ToArray());
        }

        sealed class ScriptFailed : Exception
        {
            public readonly string Reply;
            public ScriptFailed(string reply) { Reply = reply; }
        }

        static void Call(Behaviour b, string name, params object[] args)
        {
            var type = b.GetType();
            if (!methods.TryGetValue((type, name), out var m))
            {
                m = type.GetMethod(name, BindingFlags.Instance | BindingFlags.Public | BindingFlags.NonPublic);
                if (m != null && m.GetParameters().Length != args.Length) m = null;
                methods[(type, name)] = m;
            }
            if (m == null) return;
            Run(b, () => m.Invoke(b, args));
        }

        /// <summary>Run script code; a mistake stops the step and is sent to TerraForge.</summary>
        static void Run(Behaviour owner, Action code)
        {
            current = owner;
            try
            {
                code();
                // Mistakes after an await in an async void method arrive here.
                while (context.Queue.Count > 0)
                {
                    var (d, s) = context.Queue.Dequeue();
                    d(s);
                }
            }
            catch (Exception e)
            {
                var inner = e is TargetInvocationException t && t.InnerException != null ? t.InnerException : e;
                var (file, line) = Where(inner);
                throw new ScriptFailed(Error(owner, inner.Message, file, line));
            }
            finally
            {
                current = null;
            }
        }

        static (string, int?) Where(Exception e)
        {
            var frames = new StackTrace(e, true).GetFrames() ?? Array.Empty<StackFrame>();
            foreach (var f in frames)
            {
                string file = f.GetFileName();
                if (string.IsNullOrEmpty(file)) continue;
                string name = Path.GetFileName(file);
                if (name == "TerraForge.cs" || name == "Host.cs") continue;
                int line = f.GetFileLineNumber();
                return (name, line > 0 ? line : null);
            }
            return (null, null);
        }

        static string Error(Behaviour b, string message, string file, int? line)
        {
            using var ms = new MemoryStream();
            using (var w = new Utf8JsonWriter(ms))
            {
                w.WriteStartObject();
                w.WriteStartObject("error");
                w.WriteString("class", b?.GetType().Name ?? "");
                w.WriteString("message", message ?? "");
                if (file != null) w.WriteString("file", file);
                if (line.HasValue) w.WriteNumber("line", line.Value);
                w.WriteEndObject();
                w.WriteEndObject();
            }
            return Encoding.UTF8.GetString(ms.ToArray());
        }

        static Position Pos(JsonElement a, int at) =>
            new Position(a[at].GetSingle(), a[at + 1].GetSingle(), a[at + 2].GetSingle());

        /// <summary>Every behaviour class, its [Tweak] values and [Action] methods, for the Inspector.</summary>
        static string Describe()
        {
            using var ms = new MemoryStream();
            using (var w = new Utf8JsonWriter(ms))
            {
                w.WriteStartObject();
                w.WriteStartArray("classes");
                foreach (var t in Kinds())
                {
                    w.WriteStartObject();
                    w.WriteString("class", t.Name);
                    w.WriteStartArray("tweaks");
                    Behaviour made = null;
                    try { made = (Behaviour)Activator.CreateInstance(t); } catch { }
                    foreach (var f in t.GetFields(BindingFlags.Instance | BindingFlags.Public | BindingFlags.NonPublic))
                    {
                        if (f.GetCustomAttribute<TweakAttribute>() == null) continue;
                        object v = made != null ? f.GetValue(made) : null;
                        double number = v switch { float x => x, int x => x, bool x => x ? 1 : 0, _ => 0 };
                        string kind = f.FieldType == typeof(bool) ? "yesno" : f.FieldType == typeof(string) ? "text" : "number";
                        w.WriteStartObject();
                        w.WriteString("name", f.Name);
                        w.WriteString("kind", kind);
                        w.WriteNumber("value", number);
                        w.WriteEndObject();
                    }
                    w.WriteEndArray();
                    w.WriteStartArray("actions");
                    foreach (var m in t.GetMethods(BindingFlags.Instance | BindingFlags.Public | BindingFlags.DeclaredOnly))
                    {
                        if (m.GetCustomAttribute<ActionAttribute>() != null) w.WriteStringValue(m.Name);
                    }
                    w.WriteEndArray();
                    w.WriteEndObject();
                }
                w.WriteEndArray();
                w.WriteEndObject();
            }
            return Encoding.UTF8.GetString(ms.ToArray());
        }
    }

    sealed class HostContext : SynchronizationContext
    {
        public readonly Queue<(SendOrPostCallback, object)> Queue = new Queue<(SendOrPostCallback, object)>();
        public override void Post(SendOrPostCallback d, object state) => Queue.Enqueue((d, state));
        public override void Send(SendOrPostCallback d, object state) => d(state);
    }
}
