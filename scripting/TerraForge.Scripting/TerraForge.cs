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
    public sealed class Thing : IEquatable<Thing>
    {
        public readonly ulong Id;
        internal Thing(ulong id) { Id = id; }

        /// <summary>Where the thing is now.</summary>
        public Position Position => Host.PositionOf(Id);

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
    /// WhenKeyPressed(string key), WhenKeyReleased(string key), WhenSomethingEnters(Thing other),
    /// WhenSomethingLeaves(Thing other), WhenSomethingTouches(Thing other),
    /// WhenTimerEnds(string timer), WhenMessageArrives(string message) and
    /// WhenButtonPressed(string button). Phones have their own, listed in Phones.cs.
    /// </summary>
    public abstract partial class Behaviour
    {
        internal ulong? me;
        internal readonly Dictionary<string, ulong> timers = new Dictionary<string, ulong>();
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

        public void ShowText(string text) => Host.Text(text ?? "");
        public void SendMessage(string message) => Host.Message(message ?? "");
        public void StartTimer(string timer, float seconds) => timers[timer ?? ""] = Host.Step + Host.StepsFor(seconds);
        public void StopPlay() => Host.Stop();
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

        static Thing Need(Thing thing, string what) =>
            thing ?? throw new InvalidOperationException($"There is no thing to {what}. Put this behaviour on a thing, or pass one in.");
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
