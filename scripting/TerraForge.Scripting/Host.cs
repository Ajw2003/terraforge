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
        internal static bool InFrame;
        internal static float FrameSeconds;
        internal static float Speed = 1f;

        internal static void SetSpeed(float speed)
        {
            Speed = Math.Max(0f, speed);
            float s = Speed;
            commands.Add(w => w.WriteNumber("speed", s));
        }
        internal static ulong Step;
        internal static ulong PlayerId;

        /// <summary>PlayerPrefs: what is saved under each key, an int, a float or a string.</summary>
        internal static readonly Dictionary<string, object> Saved = new Dictionary<string, object>();

        internal static void Save(string key, object value)
        {
            if (key == null) throw new ArgumentNullException(nameof(key));
            Saved[key] = value;
            string kind = value is int ? "int" : value is float ? "float" : "string";
            commands.Add(w =>
            {
                w.WriteStartArray("save");
                w.WriteStringValue(key);
                w.WriteStartObject();
                if (value is int i) w.WriteNumber(kind, i);
                else if (value is float f) w.WriteNumber(kind, f);
                else w.WriteString(kind, (string)value);
                w.WriteEndObject();
                w.WriteEndArray();
            });
        }

        internal static void DeleteSaved(string key)
        {
            if (key != null && Saved.Remove(key)) commands.Add(w => w.WriteString("delete_saved", key));
        }

        internal static void DeleteAllSaved()
        {
            Saved.Clear();
            commands.Add(w => w.WriteBoolean("delete_all_saved", true));
        }

        /// <summary>The playing scene's name, from the first step.</summary>
        internal static string SceneName = "";

        internal static void LoadScene(string name)
        {
            if (string.IsNullOrWhiteSpace(name)) throw new ArgumentException("LoadScene needs the name of a scene.");
            commands.Add(w => w.WriteString("load_scene", name.Trim()));
        }

        static void ReadSaved(JsonElement step)
        {
            if (step.TryGetProperty("scene", out var scene) && scene.ValueKind == JsonValueKind.String)
                SceneName = scene.GetString() ?? "";
            if (!step.TryGetProperty("saved", out var all) || all.ValueKind != JsonValueKind.Object) return;
            Saved.Clear();
            foreach (var entry in all.EnumerateObject())
                foreach (var v in entry.Value.EnumerateObject())
                    Saved[entry.Name] = v.Name == "int" ? v.Value.GetInt32()
                        : v.Name == "float" ? v.Value.GetSingle()
                        : (object)(v.Value.GetString() ?? "");
        }

        static readonly Dictionary<ulong, Position> positions = new Dictionary<ulong, Position>();
        static readonly Dictionary<ulong, Rotation> rotations = new Dictionary<ulong, Rotation>();
        static readonly Dictionary<ulong, float> sizes = new Dictionary<ulong, float>();
        /// <summary>Every thing's name and what it is a copy of, in the order they were placed.</summary>
        static readonly List<(ulong id, string name, string kind)> names = new List<(ulong, string, string)>();
        /// <summary>Copies made while playing have ids with this bit; a script's copies have <see cref="ScriptCopyBit"/> too.</summary>
        const ulong CopyBit = 1UL << 61;
        const ulong ScriptCopyBit = 1UL << 60;
        const int MaxCopies = 10_000;
        static ulong scriptCopies;
        /// <summary>A copy to the placed thing it was copied from.</summary>
        static readonly Dictionary<ulong, ulong> copyOf = new Dictionary<ulong, ulong>();
        /// <summary>An attached thing to what carries it.</summary>
        static readonly Dictionary<ulong, ulong> parents = new Dictionary<ulong, ulong>();
        /// <summary>Behaviours on copies made this step: they join at the start of the next one, with WhenPlayStarts.</summary>
        static readonly List<Behaviour> fresh = new List<Behaviour>();
        static Position playerPosition;
        static float playerYaw;
        static readonly List<Behaviour> running = new List<Behaviour>();
        /// <summary>Things hidden or destroyed now: their behaviours wait or have stopped.</summary>
        static readonly HashSet<ulong> gone = new HashSet<ulong>();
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

        /// <summary>A copy of a thing, as Unity's Instantiate: TerraForge makes it in the world when the step ends.</summary>
        internal static ulong Copy(ulong original, Position at, Rotation rotation)
        {
            int index = names.FindIndex(n => n.id == original);
            if (index < 0) throw new InvalidOperationException("There is no thing to copy: it may have fallen out of the world.");
            if (copyOf.Count >= MaxCopies)
                throw new InvalidOperationException("10,000 copies are in play, so play paused. Make copies when something happens, like a key or a timer, rather than every step.");
            ulong id = CopyBit | ScriptCopyBit | ++scriptCopies;
            rotation = rotation.Normalized;
            Made(id, original, at, rotation, SizeOf(original), null, names[index].kind);
            commands.Add(w =>
            {
                w.WriteStartArray("copy");
                w.WriteNumberValue(id);
                w.WriteNumberValue(original);
                w.WriteNumberValue(at.X);
                w.WriteNumberValue(at.Y);
                w.WriteNumberValue(at.Z);
                w.WriteNumberValue(rotation.X);
                w.WriteNumberValue(rotation.Y);
                w.WriteNumberValue(rotation.Z);
                w.WriteNumberValue(rotation.W);
                w.WriteEndArray();
            });
            return id;
        }

        /// <summary>
        /// A new copy: where it is, its name, and copies of the original's behaviours with their fields as
        /// they are now. A name of null is worked out as TerraForge does ("Coin copy 2").
        /// </summary>
        static void Made(ulong id, ulong original, Position at, Rotation rotation, float size, string name, string kind)
        {
            positions[id] = at;
            rotations[id] = rotation;
            sizes[id] = size;
            ulong root = copyOf.TryGetValue(original, out var r) ? r : original;
            name ??= $"{kind} copy {1 + copyOf.Values.Count(v => v == root)}";
            copyOf[id] = root;
            names.Add((id, name, kind));
            foreach (var b in running.Concat(fresh).Where(b => b.me == original).ToList()) fresh.Add(CloneOf(b, id));
        }

        /// <summary>A behaviour like this one on another thing, with the same fields; lists and arrays are its own.</summary>
        static Behaviour CloneOf(Behaviour b, ulong me)
        {
            var type = b.GetType();
            var c = (Behaviour)Activator.CreateInstance(type);
            for (var t = type; t != null && t != typeof(Behaviour); t = t.BaseType)
            {
                foreach (var f in t.GetFields(BindingFlags.Instance | BindingFlags.Public | BindingFlags.NonPublic | BindingFlags.DeclaredOnly))
                {
                    object v = f.GetValue(b);
                    if (v is Array a) v = a.Clone();
                    else if (v != null && v.GetType().IsGenericType && v.GetType().GetGenericTypeDefinition() == typeof(List<>))
                        v = Activator.CreateInstance(v.GetType(), v);
                    f.SetValue(c, v);
                }
            }
            c.me = me;
            return c;
        }

        internal static void Attach(ulong child, ulong? parent)
        {
            if (parent is ulong p)
            {
                for (ulong? up = p; up is ulong u; up = parents.TryGetValue(u, out var q) ? q : null)
                {
                    if (u == child) throw new InvalidOperationException("A thing can't be attached to itself, or to something attached to it.");
                }
                parents[child] = p;
            }
            else parents.Remove(child);
            commands.Add(w =>
            {
                w.WriteStartArray("attach");
                w.WriteNumberValue(child);
                if (parent is ulong to) w.WriteNumberValue(to);
                w.WriteEndArray();
            });
        }

        internal static ulong? ParentOf(ulong id) => parents.TryGetValue(id, out var p) ? p : null;

        /// <summary>The thing's behaviour of this class, made at the start or since: Unity's GetComponent.</summary>
        internal static T Get<T>(ulong id) where T : Behaviour =>
            running.Concat(fresh).OfType<T>().FirstOrDefault(b => b.me == id);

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

        // ---- Physics: questions asked in the middle of a step, and the
        // Rigidbody's commands. Values set this step are read back at once,
        // as Unity's are.
        static StreamWriter output;
        static readonly Dictionary<ulong, (Position velocity, Position spin)> setThisStep = new Dictionary<ulong, (Position, Position)>();

        static JsonElement? Ask(Action<Utf8JsonWriter> question)
        {
            using (var buffer = new MemoryStream())
            {
                using (var w = new Utf8JsonWriter(buffer))
                {
                    w.WriteStartObject();
                    w.WriteStartObject("ask");
                    question(w);
                    w.WriteEndObject();
                    w.WriteEndObject();
                }
                output.WriteLine(Encoding.UTF8.GetString(buffer.ToArray()));
            }
            output.Flush();
            string line = Console.In.ReadLine() ?? throw new InvalidOperationException("TerraForge stopped answering.");
            using var doc = JsonDocument.Parse(line);
            var a = doc.RootElement.GetProperty("answer");
            return a.ValueKind == JsonValueKind.Null ? null : a.Clone();
        }

        static Thing ThingOrNull(JsonElement e) => e.ValueKind == JsonValueKind.Number ? new Thing(e.GetUInt64()) : null;

        internal static bool Raycast(Position from, Position dir, out RaycastHit hit, float max, int layerMask)
        {
            var a = Ask(w =>
            {
                w.WriteStartArray("ray");
                foreach (var f in new[] { from.X, from.Y, from.Z, dir.X, dir.Y, dir.Z }) w.WriteNumberValue(f);
                if (float.IsFinite(max)) w.WriteNumberValue(max); else w.WriteNullValue();
                w.WriteNumberValue(layerMask);
                w.WriteEndArray();
            });
            if (a is not JsonElement r)
            {
                hit = default;
                return false;
            }
            hit = new RaycastHit
            {
                thing = ThingOrNull(r[0]),
                point = new Position(r[1].GetSingle(), r[2].GetSingle(), r[3].GetSingle()),
                normal = new Position(r[4].GetSingle(), r[5].GetSingle(), r[6].GetSingle()),
                distance = r[7].GetSingle(),
            };
            return true;
        }

        internal static List<Thing> OverlapSphere(Position centre, float radius, int layerMask)
        {
            var a = Ask(w =>
            {
                w.WriteStartArray("near");
                foreach (var f in new[] { centre.X, centre.Y, centre.Z, radius }) w.WriteNumberValue(f);
                w.WriteNumberValue(layerMask);
                w.WriteEndArray();
            });
            var found = new List<Thing>();
            if (a is JsonElement ids)
                foreach (var id in ids.EnumerateArray()) found.Add(new Thing(id.GetUInt64()));
            return found;
        }

        /// <summary>[vx, vy, vz, sx, sy, sz, mass, pushed, gravity], or null for a thing that isn't there.</summary>
        static JsonElement Body(ulong id, string what)
        {
            var a = Ask(w => w.WriteNumber("body", id));
            if (a is not JsonElement b)
                throw new NullReferenceException($"There is no thing to read the {what} of: the Thing is gone.");
            return b;
        }

        internal static Position Velocity(ulong id)
        {
            if (setThisStep.TryGetValue(id, out var set)) return set.velocity;
            var b = Body(id, "velocity");
            return new Position(b[0].GetSingle(), b[1].GetSingle(), b[2].GetSingle());
        }

        internal static Position Spin(ulong id)
        {
            if (setThisStep.TryGetValue(id, out var set)) return set.spin;
            var b = Body(id, "spin");
            return new Position(b[3].GetSingle(), b[4].GetSingle(), b[5].GetSingle());
        }

        internal static float Mass(ulong id) => Body(id, "mass")[6].GetSingle();

        internal static bool Gravity(ulong id) =>
            gravitySet.TryGetValue(id, out var on) ? on : Body(id, "gravity")[8].GetBoolean();

        static readonly Dictionary<ulong, bool> gravitySet = new Dictionary<ulong, bool>();
        static readonly Dictionary<ulong, int> layerSet = new Dictionary<ulong, int>();

        /// <summary>A thing's layer, as Unity's gameObject.layer.</summary>
        internal static int Layer(ulong id)
        {
            if (layerSet.TryGetValue(id, out var l)) return l;
            if (Ask(w => w.WriteNumber("layer", id)) is not JsonElement a)
                throw new NullReferenceException("There is no thing to read the layer of: the Thing is gone.");
            return a.GetInt32();
        }

        internal static void SetLayer(ulong id, int layer)
        {
            if (id == PlayerId)
                throw new InvalidOperationException("The player stays on Default. Set the layer of a thing.");
            if (layer < 0 || layer > 31)
                throw new ArgumentException($"There is no layer {layer}: layers go from 0 to 31. LayerMask.NameToLayer gives -1 for a name that isn't one of your layers.");
            layerSet[id] = layer;
            commands.Add(w =>
            {
                w.WriteStartArray("layer");
                w.WriteNumberValue(id);
                w.WriteNumberValue(layer);
                w.WriteEndArray();
            });
        }

        internal static void IgnoreLayers(int a, int b, bool ignore)
        {
            if (a < 0 || a > 31 || b < 0 || b > 31)
                throw new ArgumentException("There is no such layer: layers go from 0 to 31.");
            commands.Add(w =>
            {
                w.WriteStartArray("ignore_layers");
                w.WriteNumberValue(a);
                w.WriteNumberValue(b);
                w.WriteBooleanValue(ignore);
                w.WriteEndArray();
            });
        }

        /// <summary>Only things physics pushes have a velocity, forces and gravity, as only a Rigidbody does.</summary>
        static void MustBePushed(ulong id)
        {
            if (id == PlayerId)
                throw new InvalidOperationException("The player walks by its own rules, not by physics. Use it on a thing whose Moves is Pushed by physics.");
            if (!Body(id, "physics")[7].GetBoolean())
                throw new InvalidOperationException("Only things set to Pushed by physics have a velocity, forces and gravity, as only a Rigidbody does in Unity. Change its Moves in the Physics section.");
        }

        internal static void SetVelocity(ulong id, Position v)
        {
            MustBePushed(id);
            setThisStep[id] = (v, setThisStep.TryGetValue(id, out var s) ? s.spin : Spin(id));
            Command("velocity", id, v);
        }

        internal static void SetSpin(ulong id, Position v)
        {
            MustBePushed(id);
            setThisStep[id] = (setThisStep.TryGetValue(id, out var s) ? s.velocity : Velocity(id), v);
            Command("spin", id, v);
        }

        internal static void AddForce(ulong id, Position f, ForceMode mode)
        {
            MustBePushed(id);
            setThisStep.Remove(id);
            commands.Add(w =>
            {
                w.WriteStartArray("force");
                w.WriteNumberValue(id);
                w.WriteNumberValue(f.X);
                w.WriteNumberValue(f.Y);
                w.WriteNumberValue(f.Z);
                w.WriteStringValue(mode.ToString());
                w.WriteEndArray();
            });
        }

        internal static void SetGravity(ulong id, bool on)
        {
            MustBePushed(id);
            gravitySet[id] = on;
            commands.Add(w =>
            {
                w.WriteStartArray("gravity");
                w.WriteNumberValue(id);
                w.WriteBooleanValue(on);
                w.WriteEndArray();
            });
        }

        /// <summary>A message to one thing's behaviours, with a number.</summary>
        internal static void MessageTo(ulong to, string message, float value) => commands.Add(w =>
        {
            w.WriteStartArray("message_to");
            w.WriteNumberValue(to);
            w.WriteStringValue(message ?? "");
            w.WriteNumberValue(value);
            w.WriteEndArray();
        });
        internal static void Message(string message) => commands.Add(w => w.WriteString("message", message));
        internal static void Stop() => commands.Add(w => w.WriteBoolean("stop", true));
        internal static void Destroy(ulong id)
        {
            gone.Add(id);
            commands.Add(w => w.WriteNumber("destroy", id));
        }
        internal static void SetActive(ulong id, bool on) => commands.Add(w =>
        {
            w.WriteStartArray("active");
            w.WriteNumberValue(id);
            w.WriteBooleanValue(on);
            w.WriteEndArray();
        });
        internal static void Sound(string name, ulong? at) => commands.Add(w =>
        {
            w.WriteStartArray("sound");
            w.WriteStringValue(name);
            if (at.HasValue) w.WriteNumberValue(at.Value); else w.WriteNullValue();
            w.WriteEndArray();
        });
        /// <summary>The character's clip playing now, from the step.</summary>
        internal static string ClipPlaying;

        internal static void Effect(string name, ulong id, Position offset, bool stop) => commands.Add(w =>
        {
            w.WriteStartArray("effect");
            w.WriteStringValue(name);
            if (id == PlayerId) w.WriteNullValue(); else w.WriteNumberValue(id);
            w.WriteNumberValue(offset.X);
            w.WriteNumberValue(offset.Y);
            w.WriteNumberValue(offset.Z);
            w.WriteBooleanValue(stop);
            w.WriteEndArray();
        });

        internal static void Colour(ulong id, Color c) => commands.Add(w =>
        {
            w.WriteStartArray("color");
            w.WriteNumberValue(id);
            w.WriteNumberValue(c.r);
            w.WriteNumberValue(c.g);
            w.WriteNumberValue(c.b);
            w.WriteEndArray();
        });

        internal static void SunColour(Color c) => commands.Add(w =>
        {
            w.WriteStartArray("sun_color");
            w.WriteNumberValue(c.r);
            w.WriteNumberValue(c.g);
            w.WriteNumberValue(c.b);
            w.WriteEndArray();
        });

        internal static void SunBrightness(float b) => commands.Add(w => w.WriteNumber("sun_brightness", b));

        internal static void Animation(string what, string clip, float value) => commands.Add(w =>
        {
            w.WriteStartArray("animation");
            w.WriteStringValue(what);
            if (what == "play") { w.WriteStringValue(clip.Trim()); w.WriteNumberValue(value); }
            else if (what == "speed") w.WriteNumberValue(value);
            w.WriteEndArray();
        });

        internal static void SoundDo(string name, ulong? at, string what, float value) => commands.Add(w =>
        {
            w.WriteStartArray("sound_do");
            w.WriteStringValue(name);
            if (at.HasValue) w.WriteNumberValue(at.Value); else w.WriteNullValue();
            w.WriteStringValue(what);
            w.WriteNumberValue(value);
            w.WriteEndArray();
        });

        /// <summary>Sounds playing, by the name they were started with and the thing they play from.</summary>
        static readonly List<(string name, ulong? from)> playingSounds = new List<(string, ulong?)>();

        /// <summary>A sound's name as files are matched: no ending, spaces, dashes and underscores alike, any case.</summary>
        static string SoundKey(string name)
        {
            string n = (name ?? "").Trim();
            int dot = n.LastIndexOf('.');
            if (dot > 0) n = n.Substring(0, dot);
            return NameKey(n);
        }

        internal static bool SoundPlaying(string name, ulong? from)
        {
            string want = SoundKey(name);
            return playingSounds.Any(p => p.from == from && SoundKey(p.name) == want);
        }

        static void ReadPlaying(JsonElement step)
        {
            if (!step.TryGetProperty("playing", out var all) || all.ValueKind != JsonValueKind.Array) return;
            playingSounds.Clear();
            foreach (var p in all.EnumerateArray())
                playingSounds.Add((p[0].GetString() ?? "", p[1].ValueKind == JsonValueKind.Number ? p[1].GetUInt64() : (ulong?)null));
        }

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
            output = lines;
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
                    else if (root.TryGetProperty("frame", out var frame)) reply = RunFrame(frame);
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

        // Keys and the mouse for Input: the keys that went down or up, and
        // "mouse": [x, y, moved x, moved y, wheel] (x and y are null while the mouse looks around).
        static void ReadInput(JsonElement step)
        {
            var changes = new List<(bool, string)>();
            if (step.TryGetProperty("keys", out var keys))
                foreach (var k in keys.EnumerateArray()) changes.Add((k[0].GetString() == "down", k[1].GetString()));
            Vector2? at = null;
            Vector2 moved = default;
            float wheel = 0f;
            if (step.TryGetProperty("mouse", out var m) && m.ValueKind == JsonValueKind.Array)
            {
                if (m[0].ValueKind == JsonValueKind.Number) at = new Vector2(m[0].GetSingle(), m[1].GetSingle());
                moved = new Vector2(m[2].GetSingle(), m[3].GetSingle());
                wheel = m[4].GetSingle();
            }
            if (step.TryGetProperty("layers", out var ls) && ls.ValueKind == JsonValueKind.Array)
                LayerMask.SetNames(ls.EnumerateArray().Select(n => n.GetString() ?? "").ToArray());
            if (step.TryGetProperty("controls", out var cs) && cs.ValueKind == JsonValueKind.Array)
            {
                var own = new List<(string, string[], string[])>();
                foreach (var c in cs.EnumerateArray())
                    own.Add((c[0].GetString(),
                        c[1].EnumerateArray().Select(k => k.GetString()).ToArray(),
                        c[2].EnumerateArray().Select(k => k.GetString()).ToArray()));
                Input.SetControls(own);
            }
            if (step.TryGetProperty("pad", out var pad) && pad.ValueKind == JsonValueKind.Array)
                Input.SetPad(pad.EnumerateArray().Select(v => v.GetSingle()).ToArray());
            Input.BeginStep(changes, at, moved, wheel);
        }

        /// <summary>A frame: EveryFrame, as Unity's Update. At speed 0 the frame also takes the keys and screen buttons.</summary>
        static string RunFrame(JsonElement frame)
        {
            commands.Clear();
            FrameSeconds = frame.GetProperty("seconds").GetSingle();
            Speed = frame.GetProperty("speed").GetSingle();
            InFrame = true;
            try
            {
                var changes = new List<(bool, string)>();
                foreach (var k in frame.GetProperty("keys").EnumerateArray()) changes.Add((k[0].GetString() == "down", k[1].GetString()));
                if (Speed <= 0f) Input.BeginStep(changes, null, default, 0f);
                foreach (var (pressed, key) in changes)
                    foreach (var b in running) Call(b, pressed ? "WhenKeyPressed" : "WhenKeyReleased", key);
                foreach (var pressed in frame.GetProperty("buttons").EnumerateArray())
                    foreach (var b in running) Call(b, "WhenButtonPressed", pressed.GetString());
                foreach (var b in running) Call(b, "EveryFrame", FrameSeconds);
                foreach (var b in running)
                {
                    foreach (var (name, value) in b.Vars.TakeChanged()) Value(name, value);
                    SendPublicFields(b);
                }
                Input.ClearEdges();
            }
            catch (ScriptFailed failed)
            {
                return failed.Reply;
            }
            finally
            {
                InFrame = false;
            }
            return CommandsReply();
        }

        static string RunStep(JsonElement step)
        {
            Step = step.GetProperty("n").GetUInt64();
            if (step.TryGetProperty("speed", out var speed)) Speed = speed.GetSingle();
            playerPosition = Pos(step.GetProperty("player"), 0);
            if (step.TryGetProperty("yaw", out var yaw)) playerYaw = yaw.GetSingle();
            foreach (var t in step.GetProperty("moved").EnumerateArray()) ReadThing(t);
            gone.Clear();
            if (step.TryGetProperty("gone", out var away))
                foreach (var g in away.EnumerateArray()) gone.Add(g.GetUInt64());
            ReadPhones(step);
            ReadInput(step);
            ReadSaved(step);
            ReadPlaying(step);
            ClipPlaying = step.TryGetProperty("clip", out var clip) && clip.ValueKind == JsonValueKind.String ? clip.GetString() : null;
            commands.Clear();
            setThisStep.Clear();
            gravitySet.Clear();
            layerSet.Clear();
            // Copies made last step start now, before anything else runs.
            var starting = fresh.ToList();
            fresh.Clear();
            running.AddRange(starting);
            if (step.TryGetProperty("made", out var made))
            {
                // [id, original, x, y, z, qx, qy, qz, qw, size, name, kind]
                foreach (var m in made.EnumerateArray())
                {
                    ulong id = m[0].GetUInt64();
                    string name = m[10].GetString() ?? "", kind = m[11].GetString() ?? "";
                    int known = names.FindIndex(n => n.id == id);
                    if (known >= 0) names[known] = (id, name, kind);
                    else Made(id, m[1].GetUInt64(), Pos(m, 2),
                        new Rotation(m[5].GetSingle(), m[6].GetSingle(), m[7].GetSingle(), m[8].GetSingle()),
                        m[9].GetSingle(), name, kind);
                }
            }
            if (step.TryGetProperty("attached", out var attached))
            {
                parents.Clear();
                foreach (var a in attached.EnumerateArray()) parents[a[0].GetUInt64()] = a[1].GetUInt64();
            }
            try
            {
                foreach (var b in starting) Call(b, "WhenMade");
                foreach (var b in starting) Call(b, "WhenPlayStarts");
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
                if (first)
                {
                    foreach (var b in running) Call(b, "WhenMade");
                    foreach (var b in running) Call(b, "WhenPlayStarts");
                }
                foreach (var e in step.GetProperty("events").EnumerateArray())
                {
                    string kind = e.GetProperty("kind").GetString();
                    ulong me = e.GetProperty("me").GetUInt64();
                    string life = kind switch { "shown" => "WhenShown", "hidden" => "WhenHidden", "destroyed" => "WhenDestroyed", _ => null };
                    if (life != null)
                    {
                        // These run though the thing is hidden or destroyed.
                        foreach (var b in running.Where(b => b.me == me)) CallLife(b, life);
                        continue;
                    }
                    Thing other = e.TryGetProperty("other", out var o) && o.ValueKind == JsonValueKind.Number ? new Thing(o.GetUInt64()) : null;
                    string method = kind switch { "enters" => "WhenSomethingEnters", "leaves" => "WhenSomethingLeaves", "untouches" => "WhenSomethingStopsTouching", _ => "WhenSomethingTouches" };
                    if (e.TryGetProperty("touch", out var t))
                    {
                        var touch = new Touch
                        {
                            point = new Position(t[0].GetSingle(), t[1].GetSingle(), t[2].GetSingle()),
                            normal = new Position(t[3].GetSingle(), t[4].GetSingle(), t[5].GetSingle()),
                            speed = t[6].GetSingle(),
                        };
                        // WhenSomethingTouches(Thing other) without the touch works too.
                        foreach (var b in running.Where(b => b.me == me))
                            if (!Call(b, method, other, touch)) Call(b, method, other);
                    }
                    else foreach (var b in running.Where(b => b.me == me)) Call(b, method, other);
                }
                foreach (var k in step.GetProperty("keys").EnumerateArray())
                {
                    string method = k[0].GetString() == "down" ? "WhenKeyPressed" : "WhenKeyReleased";
                    foreach (var b in running) Call(b, method, k[1].GetString());
                }
                foreach (var b in running)
                {
                    if (b.me.HasValue && gone.Contains(b.me.Value)) continue;
                    var ended = b.timers.Where(t => t.Value <= Step).Select(t => t.Key).ToList();
                    foreach (var name in ended)
                    {
                        if (b.repeats.TryGetValue(name, out var every)) b.timers[name] = Step + Math.Max(1UL, every);
                        else b.timers.Remove(name);
                        Call(b, "WhenTimerEnds", name);
                    }
                }
                if (step.TryGetProperty("clips_ended", out var clipsEnded))
                    foreach (var c in clipsEnded.EnumerateArray())
                        foreach (var b in running) Call(b, "WhenClipEnds", c.GetString());
                foreach (var m in step.GetProperty("messages").EnumerateArray())
                {
                    // [name, the thing it is for or null, number]; older lines sent just the name.
                    string name = m.ValueKind == JsonValueKind.String ? m.GetString() : m[0].GetString();
                    ulong? to = m.ValueKind == JsonValueKind.Array && m[1].ValueKind == JsonValueKind.Number ? m[1].GetUInt64() : null;
                    float value = m.ValueKind == JsonValueKind.Array ? m[2].GetSingle() : 0f;
                    foreach (var b in running.Where(b => to == null || b.me == to))
                    {
                        // WhenMessageArrives(string message, float value), or the older (string message).
                        if (!Call(b, "WhenMessageArrives", name, value)) Call(b, "WhenMessageArrives", name);
                    }
                }
                if (step.TryGetProperty("buttons", out var buttons))
                {
                    foreach (var pressed in buttons.EnumerateArray())
                        foreach (var b in running) Call(b, "WhenButtonPressed", pressed.GetString());
                }
                RunPhoneEvents();
                foreach (var b in running) Call(b, "EveryStep", StepSeconds);
                foreach (var b in running) Call(b, "AfterEveryStep", StepSeconds);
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
            return CommandsReply();
        }

        /// <summary>The commands the scripts gave, as the reply line.</summary>
        static string CommandsReply()
        {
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

        /// <summary>WhenShown, WhenHidden or WhenDestroyed: run though the thing is away or the rules are off.</summary>
        static void CallLife(Behaviour b, string name)
        {
            var m = b.GetType().GetMethods(BindingFlags.Instance | BindingFlags.Public | BindingFlags.NonPublic)
                .FirstOrDefault(x => x.Name == name && x.GetParameters().Length == 0);
            if (m != null) Run(b, () => m.Invoke(b, null));
        }

        /// <summary>A behaviour's waiting methods stop: StopAllCoroutines.</summary>
        internal static void StopWaiting(Behaviour b) => later.RemoveAll(l => l.owner == b);

        /// <summary>Run an event method that takes these values; false when the class has none.</summary>
        static bool Call(Behaviour b, string name, params object[] args)
        {
            // A hidden or destroyed thing's rules wait: nothing more to call.
            if (b.me.HasValue && gone.Contains(b.me.Value)) return true;
            // Rules turned off start nothing, as a disabled MonoBehaviour.
            if (!b.enabled) return true;
            var type = b.GetType();
            var key = (type, name + "/" + args.Length);
            if (!methods.TryGetValue(key, out var m))
            {
                m = type.GetMethods(BindingFlags.Instance | BindingFlags.Public | BindingFlags.NonPublic)
                    .FirstOrDefault(x => x.Name == name && x.GetParameters().Length == args.Length);
                methods[key] = m;
            }
            if (m == null) return false;
            Run(b, () => m.Invoke(b, args));
            return true;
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
