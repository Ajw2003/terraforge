using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Text.RegularExpressions;
using UnityEditor;
using UnityEngine;

namespace TerraForge.EditorTools
{
    /// <summary>Recognises Humanoid bone names from common tools (Unity, Mixamo, Blender, Unreal), as tf_anim::names does.</summary>
    public static class HumanNames
    {
        public static readonly string[] Bones =
        {
            "Hips", "Spine", "Chest", "UpperChest", "Neck", "Head",
            "LeftShoulder", "LeftUpperArm", "LeftLowerArm", "LeftHand",
            "RightShoulder", "RightUpperArm", "RightLowerArm", "RightHand",
            "LeftUpperLeg", "LeftLowerLeg", "LeftFoot", "LeftToes",
            "RightUpperLeg", "RightLowerLeg", "RightFoot", "RightToes",
        };

        /// <summary>"mixamorig:LeftForeArm", "forearm.L" and "lowerarm_l" all give "LeftLowerArm".</summary>
        public static string Humanoid(string name)
        {
            string shortName = name.Split(':', '|').Last();
            if (Bones.Contains(shortName)) return shortName;
            var (side, rest) = SplitSide(shortName);
            string key = new string(rest.Where(char.IsLetterOrDigit).ToArray()).ToLowerInvariant();
            string part;
            switch (key)
            {
                case "hips": case "pelvis": case "hip": part = side == null ? "Hips" : null; break;
                case "spine": case "spine01": case "spine1": case "spine001": case "abdomen": part = "Spine"; break;
                case "spine02": case "spine2": case "spine002": case "chest": part = "Chest"; break;
                case "spine03": case "spine3": case "spine003": case "upperchest": part = "UpperChest"; break;
                case "neck": case "neck01": case "neck1": part = "Neck"; break;
                case "head": part = "Head"; break;
                case "shoulder": case "clavicle": case "collar": part = "Shoulder"; break;
                case "arm": case "upperarm": case "uparm": case "humerus": part = "UpperArm"; break;
                case "forearm": case "lowerarm": case "elbow": part = "LowerArm"; break;
                case "hand": case "wrist": part = "Hand"; break;
                case "upleg": case "upperleg": case "thigh": case "femur": part = "UpperLeg"; break;
                case "leg": case "lowerleg": case "calf": case "shin": case "knee": part = "LowerLeg"; break;
                case "foot": case "ankle": part = "Foot"; break;
                case "toebase": case "toe": case "toes": case "ball": part = "Toes"; break;
                default: part = null; break;
            }
            if (part == null) return null;
            string full = (side ?? "") + part;
            return Bones.Contains(full) ? full : null;
        }

        static (string side, string rest) SplitSide(string name)
        {
            string lower = name.ToLowerInvariant();
            foreach (var (word, side) in new[] { ("left", "Left"), ("right", "Right") })
            {
                if (lower.StartsWith(word)) return (side, name.Substring(word.Length));
                if (lower.EndsWith(word)) return (side, name.Substring(0, name.Length - word.Length));
            }
            foreach (char sep in new[] { '.', '_', ' ', '-' })
                foreach (var (letter, side) in new[] { ('l', "Left"), ('r', "Right") })
                {
                    if (lower.Length > 2 && lower[lower.Length - 2] == sep && lower[lower.Length - 1] == letter) return (side, name.Substring(0, name.Length - 2));
                    if (lower.Length > 2 && lower[0] == letter && lower[1] == sep) return (side, name.Substring(2));
                }
            return (null, name);
        }
    }

    /// <summary>
    /// TerraForge's ready-made poses and starter clips (tf_anim::library), and reaching with a hand or
    /// foot (tf_anim::ik), working on a character's Unity bones.
    /// </summary>
    public static class Poses
    {
        internal enum MoveKind { Turn, Point, Shift }

        internal struct Move
        {
            public string bone; public MoveKind kind; public Vector3 v;
            public Move(string bone, MoveKind kind, float x, float y, float z) { this.bone = bone; this.kind = kind; v = new Vector3(x, y, z); }
        }

        static Move Turn(string b, float x, float y, float z) => new Move(b, MoveKind.Turn, x, y, z);
        static Move Point(string b, float x, float y, float z) => new Move(b, MoveKind.Point, x, y, z);
        static Move Shift(string b, float x, float y, float z) => new Move(b, MoveKind.Shift, x, y, z);

        public class Recipe
        {
            public string name, help;
            internal List<Move> moves = new List<Move>();
            internal Func<int, int, float> chainAngle;
        }

        // ---------- recipes (TerraForge's space: X is the character's left, Y up, Z forward) ----------

        static List<Move> Mirror(List<Move> left)
        {
            var output = new List<Move>(left);
            foreach (var m in left)
            {
                if (!m.bone.StartsWith("Left")) continue;
                string right = "Right" + m.bone.Substring(4);
                var v = m.kind == MoveKind.Turn ? new Vector3(m.v.x, -m.v.y, -m.v.z) : new Vector3(-m.v.x, m.v.y, m.v.z);
                output.Add(new Move(right, m.kind, v.x, v.y, v.z));
            }
            return output;
        }

        static List<Move> ArmsDown() => Mirror(new List<Move> { Point("LeftUpperArm", 0.2f, -1f, 0f), Point("LeftLowerArm", 0.12f, -1f, 0.08f) });

        static List<Move> WalkFrame(float phase)
        {
            float swing = 25f * Mathf.Deg2Rad * phase;
            Move Leg(string b, float s) => Point(b, 0f, -Mathf.Cos(swing), Mathf.Sin(swing * s));
            Move Knee(string b, float s)
            {
                float lift = (1f - Mathf.Abs(phase)) * 0.6f * (s * phase >= 0f ? 1f : 0.2f);
                return Point(b, 0f, -1f, Mathf.Sin(swing * s) * 0.3f - lift);
            }
            Move Arm(string b, float s) => Point(b, 0.2f * s, -1f, -Mathf.Sin(swing * s) * 0.8f);
            return new List<Move>
            {
                Leg("LeftUpperLeg", 1f), Knee("LeftLowerLeg", 1f), Leg("RightUpperLeg", -1f), Knee("RightLowerLeg", -1f),
                Arm("LeftUpperArm", 1f), Arm("RightUpperArm", -1f),
                Point("LeftLowerArm", 0.15f, -1f, 0.3f), Point("RightLowerArm", -0.15f, -1f, 0.3f),
                Shift("Hips", 0f, -0.02f * (1f - Mathf.Abs(phase)) - 0.01f, 0f),
                Turn("Chest", 0f, 6f * phase, 0f),
            };
        }

        static List<Move> WaveFrame(float swing)
        {
            var m = ArmsDown();
            m.Add(Point("RightUpperArm", -1f, 0.45f, 0.15f));
            m.Add(Point("RightLowerArm", -0.1f - 0.45f * swing, 1f, 0.1f));
            return m;
        }

        static List<Move> FourLegWalkFrame(float phase)
        {
            float swing = 20f * Mathf.Deg2Rad * phase;
            Move Leg(string b, float s) => Point(b, 0f, -Mathf.Cos(swing), Mathf.Sin(swing * s));
            return new List<Move>
            {
                Leg("LeftFrontUpperLeg", 1f), Leg("RightBackUpperLeg", 1f), Leg("RightFrontUpperLeg", -1f), Leg("LeftBackUpperLeg", -1f),
                Leg("LeftFrontLowerLeg", 1f), Leg("RightBackLowerLeg", 1f), Leg("RightFrontLowerLeg", -1f), Leg("LeftBackLowerLeg", -1f),
                Turn("Neck", 3f * phase, 0f, 0f),
            };
        }

        public static List<Recipe> For(RigBody body)
        {
            switch (body)
            {
                case RigBody.TwoLegs:
                    var sitting = ArmsDown();
                    sitting.AddRange(Mirror(new List<Move> { Point("LeftUpperLeg", 0.1f, -0.05f, 1f), Point("LeftLowerLeg", 0f, -1f, 0.1f), Point("LeftLowerArm", 0.1f, -0.3f, 1f) }));
                    sitting.Add(Shift("Hips", 0f, -0.2f, 0f));
                    return new List<Recipe>
                    {
                        new Recipe { name = "Arms down", help = "Standing up straight with the arms relaxed at the sides.", moves = ArmsDown() },
                        new Recipe { name = "Arms out (T pose)", help = "Arms straight out to the sides. Many tools expect this pose.", moves = Mirror(new List<Move> { Point("LeftUpperArm", 1f, 0f, 0f), Point("LeftLowerArm", 1f, 0f, 0f), Point("LeftUpperLeg", 0f, -1f, 0f), Point("LeftLowerLeg", 0f, -1f, 0f) }) },
                        new Recipe { name = "Sitting", help = "Sitting on a seat, thighs level and lower legs straight down.", moves = sitting },
                        new Recipe { name = "Reaching up", help = "Both arms stretched straight up.", moves = Mirror(new List<Move> { Point("LeftUpperArm", 0.2f, 1f, 0f), Point("LeftLowerArm", 0.1f, 1f, 0f) }) },
                        new Recipe { name = "Walking step", help = "Halfway through a step: left leg forward, right arm forward.", moves = WalkFrame(1f) },
                        new Recipe { name = "Waving", help = "Right hand raised and waving.", moves = WaveFrame(0f) },
                    };
                case RigBody.FourLegs:
                    return new List<Recipe>
                    {
                        new Recipe { name = "Sitting", help = "Back end down, front legs straight.", moves = new List<Move>
                        {
                            Turn("Hips", 20f, 0f, 0f), Turn("Spine", 10f, 0f, 0f),
                            Point("LeftBackUpperLeg", 0f, -0.3f, 1f), Point("RightBackUpperLeg", 0f, -0.3f, 1f),
                            Point("LeftBackLowerLeg", 0f, -0.2f, -1f), Point("RightBackLowerLeg", 0f, -0.2f, -1f),
                            Point("LeftFrontUpperLeg", 0f, -1f, 0.05f), Point("RightFrontUpperLeg", 0f, -1f, 0.05f),
                            Turn("Neck", -15f, 0f, 0f),
                        } },
                        new Recipe { name = "Head down", help = "Lowers the neck and head, as if sniffing the ground.", moves = new List<Move> { Turn("Neck", 40f, 0f, 0f), Turn("Head", 15f, 0f, 0f) } },
                        new Recipe { name = "Walking step", help = "Left front and right back legs forward.", moves = FourLegWalkFrame(1f) },
                    };
                case RigBody.Chain:
                    return new List<Recipe>
                    {
                        new Recipe { name = "Curl", help = "Bends every segment the same way, into a curl.", chainAngle = (i, n) => 25f },
                        new Recipe { name = "S shape", help = "Bends the front half one way and the back half the other way.", chainAngle = (i, n) => i < n / 2f ? 30f : -30f },
                    };
                default:
                    return new List<Recipe> { new Recipe { name = "Tipped over", help = "Lies the object on its side.", moves = new List<Move> { Turn("Root", 0f, 0f, 90f) } } };
            }
        }

        // ---------- applying ----------

        /// <summary>TerraForge direction or point (left is +X) to the character's Unity space (left is -X).</summary>
        static Vector3 FromTf(Vector3 v) => new Vector3(-v.x, v.y, v.z);

        /// <summary>A TerraForge turn in the character's Unity space: mirroring X flips the turn's Y and Z parts.</summary>
        static Quaternion FromTf(Quaternion q) => new Quaternion(q.x, -q.y, -q.z, q.w);

        static int Depth(Transform t) { int d = 0; while (t.parent != null) { t = t.parent; d++; } return d; }

        /// <summary>Put every bone back in the rest pose.</summary>
        public static void Rest(TerraForgeRig rig)
        {
            for (int i = 0; i < rig.bones.Count && i < rig.restRotation.Count; i++)
            {
                var b = rig.bones[i];
                if (b == null) continue;
                b.localPosition = rig.restPosition[i];
                b.localRotation = rig.restRotation[i];
            }
        }

        /// <summary>Where a bone ends: the start of the next bone in its limb, or its first child.</summary>
        static Transform NextOf(TerraForgeRig rig, string name, Transform bone)
        {
            string[] guesses =
            {
                name.Replace("Upper", "Lower"),
                name.EndsWith("LowerArm") ? name.Replace("LowerArm", "Hand") : null,
                name.EndsWith("LowerLeg") ? name.Replace("LowerLeg", "Foot") : null,
                name.EndsWith("Foot") ? name.Replace("Foot", "Toes") : null,
            };
            foreach (var g in guesses)
            {
                if (g == null || g == name) continue;
                var t = rig.Find(g);
                if (t != null && t.IsChildOf(bone)) return t;
            }
            foreach (Transform child in bone) if (rig.bones.Contains(child)) return child;
            return bone.childCount > 0 ? bone.GetChild(0) : null;
        }

        static float Height(TerraForgeRig rig)
        {
            float lo = float.MaxValue, hi = float.MinValue;
            foreach (var b in rig.bones)
            {
                if (b == null) continue;
                float y = rig.transform.InverseTransformPoint(b.position).y;
                lo = Mathf.Min(lo, y); hi = Mathf.Max(hi, y);
            }
            return Mathf.Max(hi - lo, 0.1f);
        }

        static void RotateWorld(TerraForgeRig rig, Transform bone, Quaternion tfTurn)
        {
            var r = rig.transform.rotation;
            bone.rotation = r * FromTf(tfTurn) * Quaternion.Inverse(r) * bone.rotation;
        }

        static void Run(TerraForgeRig rig, List<Move> moves)
        {
            float height = Height(rig);
            var ordered = moves.Select((m, k) => (m, k, t: rig.Find(m.bone))).Where(x => x.t != null)
                .OrderBy(x => Depth(x.t)).ThenBy(x => x.k).ToList();
            foreach (var (m, _, bone) in ordered)
            {
                switch (m.kind)
                {
                    case MoveKind.Turn:
                        RotateWorld(rig, bone, Quaternion.AngleAxis(m.v.x, Vector3.right) * Quaternion.AngleAxis(m.v.y, Vector3.up) * Quaternion.AngleAxis(m.v.z, Vector3.forward));
                        break;
                    case MoveKind.Point:
                        var next = NextOf(rig, m.bone, bone);
                        if (next == null) break;
                        var from = next.position - bone.position;
                        var to = rig.transform.TransformDirection(FromTf(m.v));
                        if (from.sqrMagnitude < 1e-12f || to.sqrMagnitude < 1e-12f) break;
                        bone.rotation = Quaternion.FromToRotation(from, to) * bone.rotation;
                        break;
                    case MoveKind.Shift:
                        bone.position += rig.transform.TransformVector(FromTf(m.v) * height);
                        break;
                }
            }
        }

        static void ChainWave(TerraForgeRig rig, Func<int, int, float> angle)
        {
            var bones = rig.bones.Where(b => b != null).OrderBy(Depth).ToList();
            if (bones.Count == 0) return;
            Vector3 dir = Vector3.zero;
            for (int i = 0; i + 1 < bones.Count; i++) dir += bones[i + 1].position - bones[i].position;
            dir = rig.transform.InverseTransformDirection(dir);
            if (dir.sqrMagnitude < 1e-12f) dir = Vector3.up;
            var axis = Mathf.Abs(dir.normalized.y) > 0.7f ? Vector3.forward : Vector3.up;
            int n = bones.Count;
            for (int i = 0; i < n; i++)
            {
                RotateWorld(rig, bones[i], Quaternion.AngleAxis(angle(i, n), axis));
            }
        }

        static void ApplyRaw(TerraForgeRig rig, Recipe recipe)
        {
            Rest(rig);
            if (recipe.chainAngle != null) ChainWave(rig, recipe.chainAngle);
            else Run(rig, recipe.moves);
        }

        /// <summary>Put a ready-made pose on the character, starting from its rest pose. Undoable.</summary>
        public static void Apply(TerraForgeRig rig, Recipe recipe)
        {
            RecordBones(rig, "Pose: " + recipe.name);
            ApplyRaw(rig, recipe);
        }

        public static void RecordBones(TerraForgeRig rig, string what)
        {
            var live = rig.bones.Where(b => b != null).Cast<UnityEngine.Object>().ToArray();
            if (live.Length > 0) Undo.RecordObjects(live, what);
        }

        /// <summary>Copy the pose of one side's arms and legs onto the other side.</summary>
        public static void CopySide(TerraForgeRig rig, bool leftToRight)
        {
            RecordBones(rig, "Copy pose to the other side");
            string from = leftToRight ? "Left" : "Right", to = leftToRight ? "Right" : "Left";
            var r = rig.transform.rotation;
            var pairs = new List<(Transform src, Transform dst, int i)>();
            for (int i = 0; i < rig.boneNames.Count; i++)
            {
                if (!rig.boneNames[i].StartsWith(from) || rig.bones[i] == null) continue;
                var dst = rig.Find(to + rig.boneNames[i].Substring(from.Length));
                if (dst != null) pairs.Add((rig.bones[i], dst, i));
            }
            foreach (var (src, dst, _) in pairs.OrderBy(p => Depth(p.src)))
            {
                int si = rig.bones.IndexOf(src), di = rig.bones.IndexOf(dst);
                if (si < 0 || di < 0 || si >= rig.restRotation.Count || di >= rig.restRotation.Count) continue;
                // How far the source bone has turned from rest, in the character's space, mirrored across its middle.
                Quaternion restWorldSrc = RestWorld(rig, src, si), restWorldDst = RestWorld(rig, dst, di);
                var delta = Quaternion.Inverse(r) * src.rotation * Quaternion.Inverse(restWorldSrc) * r;
                var mirrored = new Quaternion(delta.x, -delta.y, -delta.z, delta.w);
                dst.rotation = r * mirrored * Quaternion.Inverse(r) * restWorldDst;
            }
        }

        /// <summary>A bone's world turn in the rest pose, keeping its parents where they are now.</summary>
        static Quaternion RestWorld(TerraForgeRig rig, Transform bone, int i)
        {
            var parent = bone.parent != null ? bone.parent.rotation : Quaternion.identity;
            return parent * rig.restRotation[i];
        }

        // ---------- reaching (IK) ----------

        /// <summary>Bend the two bones above <paramref name="end"/> so it reaches <paramref name="target"/>, keeping the elbow or knee's bend.</summary>
        public static bool Reach(Transform end, Vector3 target)
        {
            var mid = end.parent;
            var root = mid != null ? mid.parent : null;
            if (root == null) return false;
            Vector3 a = root.position, b = mid.position, c = end.position;
            float l1 = Vector3.Distance(a, b), l2 = Vector3.Distance(b, c);
            if (l1 < 1e-6f || l2 < 1e-6f) return false;
            var toTarget = target - a;
            float reach = Mathf.Clamp(toTarget.magnitude, Mathf.Abs(l1 - l2) + 1e-4f, l1 + l2 - 1e-4f);
            var dir = toTarget.sqrMagnitude > 1e-12f ? toTarget.normalized : (c - a).normalized;
            var bend = (b - a) - dir * Vector3.Dot(b - a, dir);
            if (bend.sqrMagnitude < 1e-10f) bend = Vector3.Cross(dir, Vector3.right).sqrMagnitude > 1e-6f ? Vector3.Cross(dir, Vector3.right) : Vector3.Cross(dir, Vector3.forward);
            bend.Normalize();
            float cosA = Mathf.Clamp((l1 * l1 + reach * reach - l2 * l2) / (2f * l1 * reach), -1f, 1f);
            float sinA = Mathf.Sqrt(1f - cosA * cosA);
            var newB = a + dir * l1 * cosA + bend * l1 * sinA;
            root.rotation = Quaternion.FromToRotation(b - a, newB - a) * root.rotation;
            b = mid.position; c = end.position;
            var goal = a + dir * reach;
            mid.rotation = Quaternion.FromToRotation(c - b, goal - b) * mid.rotation;
            return true;
        }

        /// <summary>The bones that can be dragged to reach: hands and feet, or the end of a chain.</summary>
        public static List<(string label, Transform bone)> Reachers(TerraForgeRig rig)
        {
            var list = new List<(string, Transform)>();
            foreach (var (name, label) in new[]
            {
                ("LeftHand", "Left hand"), ("RightHand", "Right hand"), ("LeftFoot", "Left foot"), ("RightFoot", "Right foot"),
                ("LeftFrontFoot", "Left front foot"), ("RightFrontFoot", "Right front foot"), ("LeftBackFoot", "Left back foot"), ("RightBackFoot", "Right back foot"),
            })
            {
                var t = rig.Find(name);
                if (t != null && t.parent != null && t.parent.parent != null) list.Add((label, t));
            }
            return list;
        }

        // ---------- starter clips ----------

        class ClipPlan
        {
            public string name;
            public List<(float time, Action pose)> keys = new List<(float, Action)>();
        }

        static List<ClipPlan> StarterPlans(TerraForgeRig rig)
        {
            var plans = new List<ClipPlan>();
            float TwoPi = Mathf.PI * 2f;
            ClipPlan Plan(string name) { var p = new ClipPlan { name = name }; plans.Add(p); return p; }
            switch (rig.body)
            {
                case RigBody.TwoLegs:
                {
                    Action At(List<Move> extra) => () => { Rest(rig); Run(rig, ArmsDown()); Run(rig, extra); };
                    var breathe = Plan("Breathe (standing still)");
                    var breatheIn = new List<Move> { Turn("Chest", -3f, 0f, 0f), Turn("Head", 2f, 0f, 0f), Turn("LeftShoulder", 0f, 0f, 3f), Turn("RightShoulder", 0f, 0f, -3f) };
                    breathe.keys.Add((0f, At(new List<Move>())));
                    breathe.keys.Add((1.6f, At(breatheIn)));
                    breathe.keys.Add((3.2f, At(new List<Move>())));
                    var walk = Plan("Walk in place");
                    for (int k = 0; k <= 8; k++) { float ph = Mathf.Sin((k % 8) / 8f * TwoPi); walk.keys.Add((k * 0.125f, At(WalkFrame(ph)))); }
                    var wave = Plan("Wave hello");
                    for (int k = 0; k <= 8; k++) { float sw = Mathf.Sin((k % 4) / 4f * TwoPi); wave.keys.Add((k * 0.25f, At(WaveFrame(sw)))); }
                    var look = Plan("Look around");
                    float[] degs = { 0f, 35f, 35f, -35f, -35f, 0f };
                    for (int k = 0; k < degs.Length; k++) { float d = degs[k]; look.keys.Add((k * 0.8f, At(new List<Move> { Turn("Neck", 0f, d * 0.4f, 0f), Turn("Head", 0f, d * 0.6f, 0f) }))); }
                    break;
                }
                case RigBody.FourLegs:
                {
                    var walk = Plan("Walk in place");
                    for (int k = 0; k <= 8; k++) { float ph = Mathf.Sin((k % 8) / 8f * TwoPi); walk.keys.Add((k * 0.125f, () => { Rest(rig); Run(rig, FourLegWalkFrame(ph)); })); }
                    var wag = Plan("Wag and breathe");
                    for (int k = 0; k <= 8; k++)
                    {
                        float s = Mathf.Sin((k % 8) / 8f * TwoPi);
                        wag.keys.Add((k * 0.1f, () => { Rest(rig); Run(rig, new List<Move> { Turn("Tail1", 0f, 20f * s, 0f), Turn("Tail2", 0f, 15f * s, 0f), Turn("Tail3", 0f, 10f * s, 0f), Turn("Chest", -1.5f * Mathf.Abs(s), 0f, 0f) }); }));
                    }
                    break;
                }
                case RigBody.Chain:
                {
                    var wiggle = Plan("Wiggle");
                    for (int k = 0; k <= 12; k++) { float t = k / 12f; wiggle.keys.Add((t * 1.6f, () => { Rest(rig); ChainWave(rig, (seg, n) => 22f * Mathf.Sin(t * TwoPi - seg * 0.8f)); })); }
                    var sway = Plan("Gentle sway");
                    for (int k = 0; k <= 8; k++) { float s = Mathf.Sin((k % 8) / 8f * TwoPi); sway.keys.Add((k * 0.4f, () => { Rest(rig); ChainWave(rig, (seg, n) => 6f * s); })); }
                    break;
                }
                default:
                {
                    var bob = Plan("Bob up and down");
                    for (int k = 0; k <= 8; k++)
                    {
                        float s = Mathf.Sin((k % 8) / 8f * TwoPi);
                        bob.keys.Add((k * 0.25f, () => { Rest(rig); Run(rig, new List<Move> { Shift("Root", 0f, 0.08f * (s + 1f), 0f), Turn("Root", 4f * s, 0f, 0f) }); }));
                    }
                    var spin = Plan("Spin slowly");
                    for (int k = 0; k <= 4; k++) { float d = 90f * k; spin.keys.Add((k, () => { Rest(rig); Run(rig, new List<Move> { Turn("Root", 0f, d, 0f) }); })); }
                    break;
                }
            }
            return plans;
        }

        public static string[] StarterNames(TerraForgeRig rig) => StarterPlans(rig).Select(p => p.name).ToArray();

        /// <summary>
        /// Make TerraForge's starter clips for this character as Unity Animation Clips. Humanoid characters
        /// get Humanoid clips (so they also play on other Humanoid characters); others get clips that turn
        /// their bones. Returns the clips made.
        /// </summary>
        public static List<AnimationClip> MakeStarterClips(TerraForgeRig rig, Animator animator)
        {
            var made = new List<AnimationClip>();
            var root = animator != null ? animator.transform : rig.transform;
            bool human = animator != null && animator.isHuman && animator.avatar != null;
            var saved = rig.bones.Select(b => b != null ? (b.localPosition, b.localRotation) : (Vector3.zero, Quaternion.identity)).ToList();
            HumanPoseHandler handler = human ? new HumanPoseHandler(animator.avatar, root) : null;
            try
            {
                SkeletonMaker.EnsureFolder(SkeletonMaker.Folder);
                foreach (var plan in StarterPlans(rig))
                {
                    var clip = new AnimationClip { name = plan.name, frameRate = 30f };
                    if (human) BakeHumanoid(clip, plan, handler);
                    else BakeBones(clip, plan, rig, root);
                    var settings = AnimationUtility.GetAnimationClipSettings(clip);
                    settings.loopTime = true;
                    AnimationUtility.SetAnimationClipSettings(clip, settings);
                    string path = AssetDatabase.GenerateUniqueAssetPath($"{SkeletonMaker.Folder}/{SkeletonMaker.Safe(rig.name)} {SkeletonMaker.Safe(plan.name)}.anim");
                    AssetDatabase.CreateAsset(clip, path);
                    made.Add(clip);
                }
            }
            finally
            {
                handler?.Dispose();
                for (int i = 0; i < rig.bones.Count; i++)
                    if (rig.bones[i] != null) { rig.bones[i].localPosition = saved[i].Item1; rig.bones[i].localRotation = saved[i].Item2; }
            }
            return made;
        }

        static void BakeBones(AnimationClip clip, ClipPlan plan, TerraForgeRig rig, Transform root)
        {
            int n = rig.bones.Count;
            var rot = new List<Keyframe>[n, 4];
            var pos = new List<Keyframe>[n, 3];
            var last = new Quaternion[n];
            for (int i = 0; i < n; i++) { for (int c = 0; c < 4; c++) rot[i, c] = new List<Keyframe>(); for (int c = 0; c < 3; c++) pos[i, c] = new List<Keyframe>(); }
            bool first = true;
            foreach (var (time, pose) in plan.keys)
            {
                pose();
                for (int i = 0; i < n; i++)
                {
                    var b = rig.bones[i];
                    if (b == null) continue;
                    var q = b.localRotation;
                    if (!first && Quaternion.Dot(q, last[i]) < 0f) q = new Quaternion(-q.x, -q.y, -q.z, -q.w);
                    last[i] = q;
                    rot[i, 0].Add(new Keyframe(time, q.x)); rot[i, 1].Add(new Keyframe(time, q.y)); rot[i, 2].Add(new Keyframe(time, q.z)); rot[i, 3].Add(new Keyframe(time, q.w));
                    var p = b.localPosition;
                    pos[i, 0].Add(new Keyframe(time, p.x)); pos[i, 1].Add(new Keyframe(time, p.y)); pos[i, 2].Add(new Keyframe(time, p.z));
                }
                first = false;
            }
            string[] rc = { "localRotation.x", "localRotation.y", "localRotation.z", "localRotation.w" };
            string[] pc = { "localPosition.x", "localPosition.y", "localPosition.z" };
            for (int i = 0; i < n; i++)
            {
                var b = rig.bones[i];
                if (b == null || !b.IsChildOf(root)) continue;
                bool turns = Moves(rot, i, 4), shifts = Moves(pos, i, 3);
                if (!turns && !shifts) continue;
                string path = AnimationUtility.CalculateTransformPath(b, root);
                if (turns) for (int c = 0; c < 4; c++) AnimationUtility.SetEditorCurve(clip, EditorCurveBinding.FloatCurve(path, typeof(Transform), rc[c]), Smooth(rot[i, c]));
                if (shifts) for (int c = 0; c < 3; c++) AnimationUtility.SetEditorCurve(clip, EditorCurveBinding.FloatCurve(path, typeof(Transform), pc[c]), Smooth(pos[i, c]));
            }
            clip.EnsureQuaternionContinuity();
        }

        static bool Moves(List<Keyframe>[,] curves, int i, int channels)
        {
            for (int c = 0; c < channels; c++)
            {
                var keys = curves[i, c];
                for (int k = 1; k < keys.Count; k++) if (Mathf.Abs(keys[k].value - keys[0].value) > 1e-5f) return true;
            }
            return false;
        }

        static AnimationCurve Smooth(List<Keyframe> keys)
        {
            var curve = new AnimationCurve(keys.ToArray());
            for (int k = 0; k < curve.length; k++) AnimationUtility.SetKeyLeftTangentMode(curve, k, AnimationUtility.TangentMode.ClampedAuto);
            for (int k = 0; k < curve.length; k++) AnimationUtility.SetKeyRightTangentMode(curve, k, AnimationUtility.TangentMode.ClampedAuto);
            return curve;
        }

        static readonly Regex Finger = new Regex(@"^(Left|Right) (Thumb|Index|Middle|Ring|Little) (\d) (.+)$");

        /// <summary>The Animator curve name of a Humanoid muscle (finger muscles are named differently in clips).</summary>
        public static string MuscleProperty(string muscle)
        {
            var match = Finger.Match(muscle);
            return match.Success ? $"{match.Groups[1].Value}Hand.{match.Groups[2].Value}.{match.Groups[3].Value} {match.Groups[4].Value}" : muscle;
        }

        static void BakeHumanoid(AnimationClip clip, ClipPlan plan, HumanPoseHandler handler)
        {
            string[] muscles = HumanTrait.MuscleName;
            var muscleKeys = new List<Keyframe>[muscles.Length];
            for (int m = 0; m < muscles.Length; m++) muscleKeys[m] = new List<Keyframe>();
            var rootKeys = new List<Keyframe>[7];
            for (int c = 0; c < 7; c++) rootKeys[c] = new List<Keyframe>();
            var pose = new HumanPose();
            Quaternion last = Quaternion.identity;
            bool first = true;
            foreach (var (time, apply) in plan.keys)
            {
                apply();
                handler.GetHumanPose(ref pose);
                for (int m = 0; m < muscles.Length && m < pose.muscles.Length; m++) muscleKeys[m].Add(new Keyframe(time, pose.muscles[m]));
                var q = pose.bodyRotation;
                if (!first && Quaternion.Dot(q, last) < 0f) q = new Quaternion(-q.x, -q.y, -q.z, -q.w);
                last = q; first = false;
                rootKeys[0].Add(new Keyframe(time, pose.bodyPosition.x)); rootKeys[1].Add(new Keyframe(time, pose.bodyPosition.y)); rootKeys[2].Add(new Keyframe(time, pose.bodyPosition.z));
                rootKeys[3].Add(new Keyframe(time, q.x)); rootKeys[4].Add(new Keyframe(time, q.y)); rootKeys[5].Add(new Keyframe(time, q.z)); rootKeys[6].Add(new Keyframe(time, q.w));
            }
            string[] rootNames = { "RootT.x", "RootT.y", "RootT.z", "RootQ.x", "RootQ.y", "RootQ.z", "RootQ.w" };
            for (int c = 0; c < 7; c++) AnimationUtility.SetEditorCurve(clip, EditorCurveBinding.FloatCurve("", typeof(Animator), rootNames[c]), Smooth(rootKeys[c]));
            for (int m = 0; m < muscles.Length; m++)
            {
                AnimationUtility.SetEditorCurve(clip, EditorCurveBinding.FloatCurve("", typeof(Animator), MuscleProperty(muscles[m])), Smooth(muscleKeys[m]));
            }
        }

        /// <summary>A controller that plays one clip on a loop, saved next to the clip.</summary>
        public static RuntimeAnimatorController ControllerFor(AnimationClip clip)
        {
            string clipPath = AssetDatabase.GetAssetPath(clip);
            string folder = string.IsNullOrEmpty(clipPath) || !clipPath.StartsWith("Assets/") ? SkeletonMaker.Folder : Path.GetDirectoryName(clipPath).Replace('\\', '/');
            SkeletonMaker.EnsureFolder(folder);
            string path = AssetDatabase.GenerateUniqueAssetPath($"{folder}/{SkeletonMaker.Safe(clip.name)} player.controller");
            return UnityEditor.Animations.AnimatorController.CreateAnimatorControllerAtPathWithClip(path, clip);
        }
    }
}
