// Phones as motion controllers, through Drop Motion: the same words as the
// Logic graph's Phones shelf (crates/tf_logic/src/vocab.rs), so a graph shown
// as C# runs as it is. Add any of these methods to a Behaviour to hear from
// phones: WhenPhoneJoins(int phone), WhenPhoneLeaves(int phone),
// WhenPhoneSwung(int phone, float strength), WhenPhoneShaken(int phone),
// WhenPhoneThrows(int phone, float power, float angle, float aim),
// WhenPhoneButtonPressed(int phone, string button) and
// WhenPhoneButtonReleased(int phone, string button). MIT licence.

using System;
using System.Collections.Generic;
using System.Linq;
using System.Text.Json;

namespace TerraForge
{
    /// <summary>One phone's values this step. Every value is 0 (or the middle) when no phone is in the seat.</summary>
    public sealed class PhoneReading
    {
        /// <summary>Yes when a phone has this number.</summary>
        public bool Joined { get; internal set; }
        /// <summary>Leaning right (up to 1) or left (down to -1).</summary>
        public float LeftRight { get; internal set; }
        /// <summary>Tipped away from you (up to 1) or toward you (down to -1).</summary>
        public float AwayToward { get; internal set; }
        /// <summary>Turned like a key, right (up to 1) or left (down to -1).</summary>
        public float Twist { get; internal set; }
        /// <summary>Turned right (up to 1) or left (down to -1) like turning your head; 1 is 90 degrees.</summary>
        public float Turn { get; internal set; }
        public float TurnDegrees { get; internal set; }
        /// <summary>Where the phone points: 0 to 1 across, 0.5 is the middle.</summary>
        public float PointerX { get; internal set; } = 0.5f;
        /// <summary>Where the phone points: 0 to 1 up, 0.5 is the middle.</summary>
        public float PointerY { get; internal set; } = 0.5f;
        /// <summary>How fast the phone spins now, 0 to 1.</summary>
        public float SwingSpeed { get; internal set; }
        public bool Swinging { get; internal set; }
        /// <summary>The left stick on the phone's screen, -1 to 1.</summary>
        public float StickX { get; internal set; }
        public float StickY { get; internal set; }
        internal uint buttons;

        /// <summary>The lean times speed (metres a second) for one step: give it to MoveBy in EveryStep.</summary>
        public Position TiltMove(float speed) => new Position(LeftRight, 0f, -AwayToward) * (speed * Host.StepSeconds);

        /// <summary>The stick times speed (metres a second) for one step.</summary>
        public Position StickMove(float speed) => new Position(StickX, 0f, -StickY) * (speed * Host.StepSeconds);

        /// <summary>Yes while this button is held: "A", "B", "X", "Y", "Start", "Up"...</summary>
        public bool Held(string button)
        {
            int i = Array.FindIndex(Host.ButtonNames, b => string.Equals(b, button?.Trim(), StringComparison.OrdinalIgnoreCase));
            return i >= 0 && (buttons & (1u << i)) != 0;
        }

        internal void Clear()
        {
            Joined = false;
            LeftRight = AwayToward = Twist = Turn = TurnDegrees = SwingSpeed = StickX = StickY = 0f;
            PointerX = PointerY = 0.5f;
            Swinging = false;
            buttons = 0;
        }
    }

    public abstract partial class Behaviour
    {
        /// <summary>The phone with this number, 1 to 8.</summary>
        public PhoneReading Phone(float phone) => Host.Phones[Seat(phone)];

        /// <summary>How many phones are joined.</summary>
        public int PhonesJoined => Host.Phones.Count(p => p.Joined);

        /// <summary>Buzz a phone, strength 0 to 1, for up to 2 seconds. iPhones can't be buzzed by a web page.</summary>
        public void BuzzPhone(float phone, float strength, float seconds) =>
            Host.PhoneCommand("buzz", Seat(phone), strength, seconds);

        /// <summary>Make the way the phone is held now straight ahead.</summary>
        public void RecentrePhone(float phone) => Host.PhoneCommand("recentre", Seat(phone), 0f, 0f);

        static int Seat(float phone)
        {
            int n = (int)MathF.Round(phone);
            if (n < 1 || n > Host.Phones.Length)
                throw new InvalidOperationException($"There is no phone {n}. Phones are numbered 1 to {Host.Phones.Length}.");
            return n - 1;
        }
    }

    internal static partial class Host
    {
        /// <summary>Button names by bit, as Drop Motion sends them.</summary>
        internal static readonly string[] ButtonNames =
        {
            "A", "B", "X", "Y", "LB", "RB", "Select", "Start", "Home", "LS", "RS",
            "Up", "Down", "Left", "Right", "LT", "RT", "Centre",
        };

        internal static readonly PhoneReading[] Phones = Enumerable.Range(0, 8).Select(_ => new PhoneReading()).ToArray();
        static readonly List<(string kind, int seat, object[] more)> phoneEvents = new List<(string, int, object[])>();

        /// <summary>This step's phone values and events, read before any method runs.</summary>
        static void ReadPhones(JsonElement step)
        {
            foreach (var p in Phones) p.Clear();
            phoneEvents.Clear();
            if (!step.TryGetProperty("phones", out var ph) || ph.ValueKind != JsonValueKind.Object) return;
            foreach (var s in ph.GetProperty("seats").EnumerateArray())
            {
                var p = Phones[s.GetProperty("seat").GetInt32()];
                p.Joined = true;
                p.LeftRight = s.GetProperty("leftRight").GetSingle();
                p.AwayToward = s.GetProperty("awayToward").GetSingle();
                p.Twist = s.GetProperty("twist").GetSingle();
                p.Turn = s.GetProperty("turn").GetSingle();
                p.TurnDegrees = s.GetProperty("turnDegrees").GetSingle();
                p.PointerX = s.GetProperty("pointerX").GetSingle();
                p.PointerY = s.GetProperty("pointerY").GetSingle();
                p.SwingSpeed = s.GetProperty("swingSpeed").GetSingle();
                p.Swinging = s.GetProperty("swinging").GetBoolean();
                p.StickX = s.GetProperty("stickX").GetSingle();
                p.StickY = s.GetProperty("stickY").GetSingle();
                p.buttons = s.GetProperty("buttons").GetUInt32();
            }
            foreach (var e in ph.GetProperty("events").EnumerateArray())
            {
                string kind = e[0].GetString();
                int seat = e[1].GetInt32();
                var more = e.EnumerateArray().Skip(2)
                    .Select(v => v.ValueKind == JsonValueKind.String ? (object)v.GetString() : v.GetSingle())
                    .ToArray();
                phoneEvents.Add((kind, seat, more));
            }
        }

        /// <summary>Call each behaviour's phone methods for what the phones did this step.</summary>
        static void RunPhoneEvents()
        {
            foreach (var (kind, seat, more) in phoneEvents)
            {
                string method = kind switch
                {
                    "joined" => "WhenPhoneJoins",
                    "left" => "WhenPhoneLeaves",
                    "swung" => "WhenPhoneSwung",
                    "shaken" => "WhenPhoneShaken",
                    "threw" => "WhenPhoneThrows",
                    "pressed" => "WhenPhoneButtonPressed",
                    "released" => "WhenPhoneButtonReleased",
                    _ => null,
                };
                if (method == null) continue;
                var args = new object[] { seat + 1 }.Concat(more).ToArray();
                foreach (var b in running) Call(b, method, args);
            }
        }

        internal static void PhoneCommand(string what, int seat, float a, float b) => commands.Add(w =>
        {
            w.WriteStartArray(what);
            w.WriteNumberValue(seat);
            w.WriteNumberValue(a);
            w.WriteNumberValue(b);
            w.WriteEndArray();
        });
    }
}
