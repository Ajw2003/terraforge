using System;
using System.Collections.Generic;
using System.Linq;
using UnityEngine;

namespace TerraForge.EditorTools
{
    /// <summary>
    /// Guesses where a model's joints are, as TerraForge's Characters mode does (tf_anim::rig).
    /// The work is done in TerraForge's space (the character's left is +X, it faces +Z); results
    /// come back in the object's own Unity space, where its left is -X.
    /// </summary>
    public static class RigFit
    {
        public static string Label(RigBody b)
        {
            switch (b)
            {
                case RigBody.TwoLegs: return "Two legs (person)";
                case RigBody.FourLegs: return "Four legs (animal)";
                case RigBody.Chain: return "Bendy chain";
                default: return "One piece";
            }
        }

        public static string Help(RigBody b)
        {
            switch (b)
            {
                case RigBody.TwoLegs: return "A person-shaped skeleton with spine, head, arms and legs. Best when the model stands up facing forward (+Z) with its arms out to the sides.";
                case RigBody.FourLegs: return "An animal skeleton with four legs, a neck and head, and a tail if the model has one. The model should face forward (+Z).";
                case RigBody.Chain: return "A row of bones from one end of the model to the other, so it can bend and wiggle, like a snake, tail, rope or plant.";
                default: return "One bone, so the whole model moves and turns as one stiff piece, like a box or a sword.";
            }
        }

        // ---------- measuring the shape ----------

        class Shape
        {
            public Vector3[] pts;
            public Vector3 min, max, size, center;

            public Shape(Vector3[] positions, int[] triangles)
            {
                if (positions.Length == 0) { min = Vector3.zero; max = Vector3.one; }
                else
                {
                    min = positions[0]; max = positions[0];
                    foreach (var p in positions) { min = Vector3.Min(min, p); max = Vector3.Max(max, p); }
                }
                size = Vector3.Max(max - min, Vector3.one * 1e-4f);
                center = (min + max) * 0.5f;
                pts = Samples(positions, triangles, 20000);
            }

            public Vector3? Mean(Func<Vector3, bool> keep)
            {
                Vector3 sum = Vector3.zero; int n = 0;
                foreach (var p in pts) if (keep(p)) { sum += p; n++; }
                return n > 0 ? sum / n : (Vector3?)null;
            }

            public Vector3? Extreme(Func<Vector3, bool> keep, Func<Vector3, float> score)
            {
                Vector3? best = null; float bestScore = float.NegativeInfinity;
                foreach (var p in pts)
                {
                    if (!keep(p)) continue;
                    float s = score(p);
                    if (s > bestScore) { bestScore = s; best = p; }
                }
                return best;
            }
        }

        /// <summary>Points spread evenly over the surface, plus every corner.</summary>
        public static Vector3[] Samples(Vector3[] positions, int[] tris, int count)
        {
            int triCount = tris.Length / 3;
            var areas = new float[triCount];
            float total = 0f;
            for (int t = 0; t < triCount; t++)
            {
                Vector3 a = positions[tris[3 * t]], b = positions[tris[3 * t + 1]], c = positions[tris[3 * t + 2]];
                areas[t] = Vector3.Cross(b - a, c - a).magnitude * 0.5f;
                total += areas[t];
            }
            if (total <= 0f || float.IsNaN(total) || float.IsInfinity(total)) return (Vector3[])positions.Clone();
            var outPts = new List<Vector3>(count + positions.Length);
            uint rng = 0x9E3779B9u;
            float Next() { rng ^= rng << 13; rng ^= rng >> 17; rng ^= rng << 5; return rng / (float)uint.MaxValue; }
            float carry = 0f;
            for (int t = 0; t < triCount; t++)
            {
                carry += areas[t] / total * count;
                while (carry >= 1f)
                {
                    carry -= 1f;
                    float u = Next(), v = Next();
                    if (u + v > 1f) { u = 1f - u; v = 1f - v; }
                    Vector3 a = positions[tris[3 * t]], b = positions[tris[3 * t + 1]], c = positions[tris[3 * t + 2]];
                    outPts.Add(a + (b - a) * u + (c - a) * v);
                }
            }
            outPts.AddRange(positions);
            return outPts.ToArray();
        }

        // ---------- the plan ----------

        class Builder
        {
            public readonly List<RigPlanBone> bones = new List<RigPlanBone>();
            public int Add(string name, string label, int parent, RigSide side, string human)
            {
                bones.Add(new RigPlanBone { name = name, label = label, parent = parent, side = side, humanName = human ?? "" });
                return bones.Count - 1;
            }
            public void Link(int bone, int child) => bones[bone].tipChild = child;
        }

        static readonly (RigSide side, string word, float sign)[] Sides = { (RigSide.Left, "Left", 1f), (RigSide.Right, "Right", -1f) };

        static Vector3 Flip(Vector3 v) => new Vector3(-v.x, v.y, v.z);

        /// <summary>Guess the joints for <paramref name="body"/> from a mesh in the object's own space.</summary>
        public static void Fit(TerraForgeRig rig, Mesh mesh)
        {
            var positions = mesh.vertices.Select(Flip).ToArray();
            var shape = new Shape(positions, mesh.triangles);
            Builder t = new Builder();
            Vector3[] heads, tips;
            switch (rig.body)
            {
                case RigBody.TwoLegs: FitTwoLegs(shape, t, out heads, out tips); break;
                case RigBody.FourLegs: FitFourLegs(shape, t, out heads, out tips); break;
                case RigBody.Chain: FitChain(shape, t, Mathf.Clamp(rig.chainBones, 2, 32), out heads, out tips); break;
                default: FitOnePiece(shape, t, out heads, out tips); break;
            }
            for (int i = 0; i < t.bones.Count; i++)
            {
                t.bones[i].head = Flip(heads[i]);
                t.bones[i].tip = Flip(tips[i]);
            }
            rig.plan = t.bones;
            rig.centerX = -shape.center.x;
        }

        static void FitTwoLegs(Shape s, Builder t, out Vector3[] heads, out Vector3[] tips)
        {
            int hips = t.Add("Hips", "Hips", -1, RigSide.Middle, "Hips");
            int spine = t.Add("Spine", "Lower back", hips, RigSide.Middle, "Spine");
            int chest = t.Add("Chest", "Chest", spine, RigSide.Middle, "Chest");
            int neck = t.Add("Neck", "Neck", chest, RigSide.Middle, "Neck");
            int head = t.Add("Head", "Head", neck, RigSide.Middle, "Head");
            t.Link(hips, spine); t.Link(spine, chest); t.Link(chest, neck); t.Link(neck, head);
            var limbs = new List<(int sh, int ua, int la, int hand)>();
            foreach (var (side, word, _) in Sides)
            {
                int sh = t.Add(word + "Shoulder", word + " shoulder", chest, side, word + "Shoulder");
                int ua = t.Add(word + "UpperArm", word + " upper arm", sh, side, word + "UpperArm");
                int la = t.Add(word + "LowerArm", word + " forearm", ua, side, word + "LowerArm");
                int hand = t.Add(word + "Hand", word + " hand", la, side, word + "Hand");
                t.Link(sh, ua); t.Link(ua, la); t.Link(la, hand);
                limbs.Add((sh, ua, la, hand));
            }
            var legs = new List<(int ul, int ll, int foot, int toes)>();
            foreach (var (side, word, _) in Sides)
            {
                int ul = t.Add(word + "UpperLeg", word + " thigh", hips, side, word + "UpperLeg");
                int ll = t.Add(word + "LowerLeg", word + " shin", ul, side, word + "LowerLeg");
                int foot = t.Add(word + "Foot", word + " foot", ll, side, word + "Foot");
                int toes = t.Add(word + "Toes", word + " toes", foot, side, word + "Toes");
                t.Link(ul, ll); t.Link(ll, foot); t.Link(foot, toes);
                legs.Add((ul, ll, foot, toes));
            }

            int n = t.bones.Count;
            heads = new Vector3[n];
            tips = new Vector3[n];
            float h = s.size.y, y0 = s.min.y, cx = s.center.x;
            float At(float f) => y0 + f * h;

            // Crotch: the top of the gap between the legs, found by slicing upward.
            float gap = Mathf.Max(0.025f * h, 0.012f * s.size.x);
            const int bins = 64;
            float? crotchFound = null;
            bool seenSplit = false;
            for (int b = 0; b < bins; b++)
            {
                float lo = At(0.65f * b / bins), hi = At(0.65f * (b + 1) / bins);
                bool any = false, middle = false, left = false, right = false;
                foreach (var p in s.pts)
                {
                    if (p.y < lo || p.y >= hi) continue;
                    any = true;
                    if (Mathf.Abs(p.x - cx) < gap) middle = true;
                    if (p.x > cx + gap) left = true;
                    if (p.x < cx - gap) right = true;
                }
                if (!any) continue;
                bool split = !middle && left && right;
                if (split) { seenSplit = true; crotchFound = hi; }
                else if (seenSplit) break;
                else if (lo > At(0.25f)) break;
            }
            float crotch = crotchFound.HasValue && crotchFound.Value > At(0.25f) ? crotchFound.Value : At(0.47f);

            float TorsoZ(float y) => s.Mean(p => Mathf.Abs(p.y - y) < 0.04f * h && Mathf.Abs(p.x - cx) < 0.12f * h)?.z ?? s.center.z;
            float neckY = At(0.86f);
            var hipP = new Vector3(cx, crotch + 0.04f * h, TorsoZ(crotch + 0.06f * h));
            var neckP = new Vector3(cx, neckY, TorsoZ(neckY));
            heads[hips] = hipP;
            heads[spine] = Vector3.Lerp(hipP, neckP, 0.28f);
            heads[chest] = Vector3.Lerp(hipP, neckP, 0.62f);
            heads[neck] = neckP;
            float headZ = TorsoZ(At(0.93f));
            heads[head] = new Vector3(cx, At(0.9f), headZ);
            tips[head] = new Vector3(cx, s.max.y, headZ);

            float bellyY = Mathf.Max(crotch, At(0.45f)) + 0.12f * h;
            float shoulderY = At(0.815f);
            float shoulderZ = TorsoZ(shoulderY);
            for (int k = 0; k < 2; k++)
            {
                float sign = Sides[k].sign;
                var (sh, ua, la, hand) = limbs[k];
                var bellyEdge = s.Extreme(p => Mathf.Abs(p.y - bellyY) < 0.03f * h && (p.x - cx) * sign > 0f, p => (p.x - cx) * sign);
                float bellyHalf = bellyEdge.HasValue ? Mathf.Abs(bellyEdge.Value.x - cx) : 0.1f * h;
                float torsoHalf = Mathf.Clamp(bellyHalf * 1.1f, 0.07f * h, 0.15f * h);
                var shoulder = new Vector3(cx + sign * torsoHalf, shoulderY, shoulderZ);
                heads[sh] = new Vector3(cx + sign * 0.035f * h, shoulderY - 0.01f * h, shoulderZ);
                heads[ua] = shoulder;
                var reach = s.Extreme(p => p.y > crotch + 0.1f * h && (p.x - cx) * sign > 0f, p => (p.x - cx) * sign);
                if (reach.HasValue && (reach.Value.x - cx) * sign > torsoHalf + 0.15f * h)
                {
                    // Arms held out: aim the arm at the far tip of the hand.
                    var far = reach.Value;
                    float handZ = s.Mean(p => Vector3.Distance(p, far) < 0.06f * h)?.z ?? far.z;
                    var tip = new Vector3(far.x, far.y, handZ);
                    var along = tip - shoulder;
                    var dir = along.sqrMagnitude > 1e-12f ? along.normalized : Vector3.right;
                    var wrist = tip - dir * Mathf.Min(0.09f * h, along.magnitude * 0.3f);
                    heads[hand] = wrist;
                    heads[la] = Vector3.Lerp(shoulder, wrist, 0.5f) - Vector3.forward * 0.01f * h;
                    tips[hand] = tip;
                }
                else
                {
                    // Arms hanging down.
                    heads[la] = shoulder + new Vector3(sign * 0.02f * h, -0.18f * h, -0.01f * h);
                    heads[hand] = shoulder + new Vector3(sign * 0.03f * h, -0.34f * h, 0f);
                    tips[hand] = shoulder + new Vector3(sign * 0.03f * h, -0.42f * h, 0f);
                }
            }

            // Legs: the middle of each leg low down, then straight up to the hip.
            float ahead = s.max.z - s.center.z, behind = s.center.z - s.min.z;
            var fa = s.Extreme(p => p.y < At(0.05f), p => p.z);
            var fb = s.Extreme(p => p.y < At(0.05f), p => -p.z);
            float feetAhead = fa.HasValue ? fa.Value.z - s.center.z : 0f;
            float feetBehind = fb.HasValue ? s.center.z - fb.Value.z : 0f;
            float forward = feetAhead + ahead * 0.1f >= feetBehind + behind * 0.1f ? 1f : -1f;
            for (int k = 0; k < 2; k++)
            {
                float sign = Sides[k].sign;
                var (ul, ll, foot, toes) = legs[k];
                bool OnSide(Vector3 p) => (p.x - cx) * sign > 0.005f * h;
                var shin = s.Mean(p => OnSide(p) && p.y > At(0.1f) && p.y < At(0.25f)) ?? new Vector3(cx + sign * 0.06f * h, At(0.2f), s.center.z);
                var ankleM = s.Mean(p => OnSide(p) && p.y > At(0.05f) && p.y < At(0.11f)) ?? shin;
                var hip = new Vector3(shin.x, crotch + 0.02f * h, hipP.z);
                var ankle = new Vector3(ankleM.x, At(0.045f), ankleM.z);
                heads[ul] = hip;
                heads[ll] = Vector3.Lerp(hip, ankle, 0.5f) + new Vector3(0f, 0.01f * h, 0.012f * h * forward);
                heads[foot] = ankle;
                var toeFound = s.Extreme(p => OnSide(p) && p.y < At(0.05f), p => p.z * forward);
                var toeTip = toeFound.HasValue ? new Vector3(ankle.x, y0, toeFound.Value.z) : ankle + Vector3.forward * forward * 0.1f * h;
                var ball = Vector3.Lerp(ankle, toeTip, 0.65f);
                heads[toes] = new Vector3(ball.x, At(0.015f), ball.z);
                tips[toes] = new Vector3(toeTip.x, At(0.01f), toeTip.z);
            }
        }

        static void FitFourLegs(Shape s, Builder t, out Vector3[] headsOut, out Vector3[] tipsOut)
        {
            float h = s.size.y, len = s.size.z, y0 = s.min.y, cx = s.center.x, cz = s.center.z;
            bool Middle(Vector3 p) => Mathf.Abs(p.z - cz) < 0.1f * len && Mathf.Abs(p.x - cx) < 0.3f * s.size.x;
            var lowest = s.Extreme(Middle, p => -p.y);
            float belly = Mathf.Clamp(lowest.HasValue ? lowest.Value.y : y0 + 0.45f * h, y0 + 0.15f * h, y0 + 0.8f * h);
            var highest = s.Extreme(Middle, p => p.y);
            float back = Mathf.Max(highest.HasValue ? highest.Value.y : s.max.y, belly);
            float spineY = belly + (back - belly) * 0.55f;

            Vector3 Leg(bool front, bool left) =>
                s.Mean(p => p.y < belly - 0.02f * h && p.y > y0 + 0.1f * h && (p.z > cz) == front && (p.x > cx) == left)
                ?? new Vector3(cx + (left ? 0.25f : -0.25f) * s.size.x, y0, cz + (front ? 0.3f : -0.3f) * len);
            float frontZ = (Leg(true, true).z + Leg(true, false).z) * 0.5f;
            float backZ = (Leg(false, true).z + Leg(false, false).z) * 0.5f;
            float BodyYAt(float z) => s.Mean(p => Mathf.Abs(p.z - z) < 0.04f * len && p.y > belly)?.y ?? spineY;

            int hips = t.Add("Hips", "Hips", -1, RigSide.Middle, "Hips");
            int spine = t.Add("Spine", "Back", hips, RigSide.Middle, "Spine");
            int chest = t.Add("Chest", "Chest", spine, RigSide.Middle, "Chest");
            int neck = t.Add("Neck", "Neck", chest, RigSide.Middle, "Neck");
            int head = t.Add("Head", "Head", neck, RigSide.Middle, "Head");
            t.Link(hips, spine); t.Link(spine, chest); t.Link(chest, neck); t.Link(neck, head);

            var heads = new List<Vector3>();
            var tips = new List<Vector3>();
            void Put(List<Vector3> list, int i, Vector3 p) { while (list.Count <= i) list.Add(Vector3.zero); list[i] = p; }
            var hipP = new Vector3(cx, spineY, backZ);
            var chestP = new Vector3(cx, spineY, frontZ);
            Put(heads, hips, hipP);
            Put(heads, spine, Vector3.Lerp(hipP, chestP, 0.5f));
            Put(heads, chest, chestP);
            var nose = s.Extreme(p => p.y > belly - 0.1f * h, p => p.z) ?? new Vector3(cx, back, s.max.z);
            float headZ = frontZ + (nose.z - frontZ) * 0.65f;
            float neckZ = frontZ + (nose.z - frontZ) * 0.3f;
            var headP = new Vector3(cx, BodyYAt(headZ), headZ);
            Put(heads, neck, new Vector3(cx, BodyYAt(neckZ), neckZ));
            Put(heads, head, headP);
            Put(tips, head, new Vector3(cx, Mathf.Max(nose.y, headP.y - 0.1f * h), nose.z));

            foreach (bool front in new[] { true, false })
            {
                foreach (var (side, word, sign) in Sides)
                {
                    string end = front ? "Front" : "Back";
                    int parent = front ? chest : hips;
                    int upper = t.Add($"{word}{end}UpperLeg", $"{word} {end.ToLowerInvariant()} upper leg", parent, side, null);
                    int lower = t.Add($"{word}{end}LowerLeg", $"{word} {end.ToLowerInvariant()} lower leg", upper, side, null);
                    int foot = t.Add($"{word}{end}Foot", $"{word} {end.ToLowerInvariant()} foot", lower, side, null);
                    t.Link(upper, lower); t.Link(lower, foot);
                    var c = Leg(front, sign > 0f);
                    var top = new Vector3(c.x, belly + (spineY - belly) * 0.3f, c.z);
                    var ankle = new Vector3(c.x, y0 + 0.08f * h, c.z);
                    float bend = (front ? -0.02f : 0.02f) * h;
                    Put(heads, upper, top);
                    Put(heads, lower, Vector3.Lerp(top, ankle, 0.5f) + Vector3.forward * bend);
                    Put(heads, foot, ankle);
                    Put(tips, foot, new Vector3(c.x, y0, c.z + 0.05f * len));
                }
            }

            // A tail, if something sticks out behind the back legs.
            var rear = s.Extreme(p => p.y > y0 + 0.1f * h, p => -p.z);
            float tailStartZ = backZ - 0.08f * len;
            if (rear.HasValue && rear.Value.z < tailStartZ - 0.05f * len)
            {
                var endP = rear.Value;
                var start = new Vector3(cx, BodyYAt(tailStartZ), tailStartZ);
                int parent = hips;
                const int count = 3;
                for (int k = 0; k < count; k++)
                {
                    int i = t.Add($"Tail{k + 1}", $"Tail {k + 1}", parent, RigSide.Middle, null);
                    if (k > 0) t.Link(parent, i);
                    float f = k / (float)count;
                    float z = start.z + (endP.z - start.z) * f;
                    float y = s.Mean(p => Mathf.Abs(p.z - z) < 0.03f * len && Mathf.Abs(p.x - cx) < 0.2f * s.size.x)?.y ?? start.y + (endP.y - start.y) * f;
                    Put(heads, i, new Vector3(cx, y, z));
                    if (k == count - 1) Put(tips, i, new Vector3(cx, endP.y, endP.z));
                    parent = i;
                }
            }

            int n = t.bones.Count;
            while (heads.Count < n) heads.Add(Vector3.zero);
            while (tips.Count < n) tips.Add(Vector3.zero);
            headsOut = heads.ToArray();
            tipsOut = tips.ToArray();
        }

        static void FitChain(Shape s, Builder t, int count, out Vector3[] heads, out Vector3[] tips)
        {
            // Run along the longest side. Upright chains start at the bottom, lying ones at the front or left.
            int axis = s.size.y >= s.size.x && s.size.y >= s.size.z ? 1 : s.size.z >= s.size.x ? 2 : 0;
            float lo = s.min[axis], hi = s.max[axis];
            bool startLow = axis == 1;
            float slab = (hi - lo) / count * 0.5f;
            Vector3 PointAt(float f)
            {
                float along = startLow ? lo + (hi - lo) * f : hi - (hi - lo) * f;
                var p = s.Mean(q => Mathf.Abs(q[axis] - along) < Mathf.Max(slab, 1e-4f)) ?? s.center;
                p[axis] = along;
                return p;
            }
            heads = new Vector3[count];
            int parent = -1;
            for (int k = 0; k < count; k++)
            {
                int i = t.Add($"Segment{k + 1}", $"Segment {k + 1}", parent, RigSide.Middle, null);
                if (parent >= 0) t.Link(parent, i);
                heads[k] = PointAt(k / (float)count);
                parent = i;
            }
            tips = new Vector3[count];
            tips[count - 1] = PointAt(1f);
        }

        static void FitOnePiece(Shape s, Builder t, out Vector3[] heads, out Vector3[] tips)
        {
            t.Add("Root", "Whole object", -1, RigSide.Middle, null);
            heads = new[] { new Vector3(s.center.x, s.min.y, s.center.z) };
            tips = new[] { new Vector3(s.center.x, s.max.y, s.center.z) };
        }

        // ---------- editing the plan ----------

        /// <summary>The plan bone on the other side of the body, or -1.</summary>
        public static int MirrorOf(TerraForgeRig rig, int bone)
        {
            string name = rig.plan[bone].name, other;
            if (name.StartsWith("Left")) other = "Right" + name.Substring(4);
            else if (name.StartsWith("Right")) other = "Left" + name.Substring(5);
            else return -1;
            return rig.plan.FindIndex(b => b.name == other);
        }

        /// <summary>Move one dot. With the rig's mirror on, the matching dot on the other side moves too.</summary>
        public static void SetDot(TerraForgeRig rig, int bone, bool tip, Vector3 pos)
        {
            if (rig.mirror && rig.plan[bone].side == RigSide.Middle) pos.x = rig.centerX;
            if (tip) rig.plan[bone].tip = pos; else rig.plan[bone].head = pos;
            if (!rig.mirror) return;
            int other = MirrorOf(rig, bone);
            if (other < 0) return;
            var flipped = new Vector3(2f * rig.centerX - pos.x, pos.y, pos.z);
            if (tip) rig.plan[other].tip = flipped; else rig.plan[other].head = flipped;
        }

        /// <summary>Reverse a chain so the other end becomes the root.</summary>
        public static void SwapChainEnds(TerraForgeRig rig)
        {
            if (rig.body != RigBody.Chain || rig.plan.Count == 0) return;
            int n = rig.plan.Count;
            var points = rig.plan.Select(b => b.head).ToList();
            points.Add(rig.plan[n - 1].tip);
            points.Reverse();
            for (int i = 0; i < n; i++) { rig.plan[i].head = points[i]; rig.plan[i].tip = Vector3.zero; }
            rig.plan[n - 1].tip = points[n];
        }

        public static float DistanceToSegment(Vector3 p, Vector3 a, Vector3 b)
        {
            var ab = b - a;
            float t = ab.sqrMagnitude > 1e-12f ? Mathf.Clamp01(Vector3.Dot(p - a, ab) / ab.sqrMagnitude) : 0f;
            return Vector3.Distance(p, a + ab * t);
        }
    }
}
