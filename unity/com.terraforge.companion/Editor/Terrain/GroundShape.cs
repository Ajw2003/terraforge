using System;
using UnityEditor;
using UnityEngine;

namespace TerraForge.EditorTools
{
    /// <summary>What a sculpt brush does to the ground under it (TerraForge's BrushMode).</summary>
    public enum SculptMode { Raise, Lower, Smooth, Flatten, Ramp, Erode }

    /// <summary>How the brush's effect fades from its centre to its edge.</summary>
    public enum SculptFalloff { Soft, Linear, Hard }

    public static class SculptWords
    {
        public static string Label(SculptMode m) => m.ToString();

        public static string Help(SculptMode m)
        {
            switch (m)
            {
                case SculptMode.Raise: return "Builds the ground up under the circle.";
                case SculptMode.Lower: return "Digs the ground down under the circle.";
                case SculptMode.Smooth: return "Evens out bumps under the circle.";
                case SculptMode.Flatten: return "Levels the ground to the height where you first clicked.";
                case SculptMode.Ramp: return "Click where a slope starts, then where it ends, to build an even slope between them.";
                default: return "Wears the ground down like rain does: steep spots crumble and water cuts small channels.";
            }
        }

        public static string History(SculptMode m)
        {
            switch (m)
            {
                case SculptMode.Raise: return "Raise ground";
                case SculptMode.Lower: return "Lower ground";
                case SculptMode.Smooth: return "Smooth ground";
                case SculptMode.Flatten: return "Flatten ground";
                case SculptMode.Ramp: return "Build a ramp";
                default: return "Erode ground";
            }
        }

        public static string StrengthUnit(SculptMode m) => m == SculptMode.Raise || m == SculptMode.Lower ? "m/s" : "per second";

        public static float Weight(SculptFalloff f, float d)
        {
            if (d >= 1f) return 0f;
            switch (f)
            {
                case SculptFalloff.Soft: { float t = 1f - d; return t * t * (3f - 2f * t); }
                case SculptFalloff.Linear: return 1f - d;
                default: return 1f;
            }
        }
    }

    /// <summary>Every erosion setting, shared by the Erode brush and Erode whole ground (TerraForge's defaults).</summary>
    [Serializable]
    public class ErosionSettings
    {
        public float rain = 1f;
        public float channelWidth = 3f;
        public float digging = 0.3f;
        public float settling = 0.3f;
        public float carry = 4f;
        public float straightness = 0.1f;
        public float drying = 0.02f;
        public int dropSteps = 40;
        public float crumbleAngle = 40f;
        public float soften = 0.2f;
        public bool removeSpikes = true;
        public int seed = 1;

        public ErosionSettings Clamped()
        {
            var c = (ErosionSettings)MemberwiseClone();
            c.rain = Mathf.Clamp(rain, 0f, 20f);
            c.channelWidth = Mathf.Clamp(channelWidth, 0.5f, 20f);
            c.digging = Mathf.Clamp01(digging);
            c.settling = Mathf.Clamp01(settling);
            c.carry = Mathf.Clamp(carry, 0.1f, 32f);
            c.straightness = Mathf.Clamp(straightness, 0f, 0.95f);
            c.drying = Mathf.Clamp(drying, 0f, 0.5f);
            c.dropSteps = Mathf.Clamp(dropSteps, 1, 500);
            c.crumbleAngle = Mathf.Clamp(crumbleAngle, 5f, 85f);
            c.soften = Mathf.Clamp01(soften);
            return c;
        }

        const string Key = "TerraForge.Erosion";
        public static ErosionSettings Load()
        {
            var e = new ErosionSettings();
            string json = EditorPrefs.GetString(Key, "");
            if (!string.IsNullOrEmpty(json))
            {
                try { JsonUtility.FromJsonOverwrite(json, e); }
                catch (ArgumentException) { e = new ErosionSettings(); }
            }
            return e;
        }
        public void Save() => EditorPrefs.SetString(Key, JsonUtility.ToJson(this));
    }

    /// <summary>
    /// A rectangle of ground heights in metres, cut out of a Unity terrain. Point (x, z) of the
    /// rectangle is point (ox + x, oz + z) of the whole terrain, and sits at world-local
    /// ((ox + x) * spacing, (oz + z) * spacing). The sculpt, erosion, hills and ramp maths are
    /// TerraForge's own (crates/tf_terrain), so the ground changes the way it does in the app.
    /// </summary>
    public class HeightGrid
    {
        public readonly int width, depth, ox, oz, fullWidth, fullDepth;
        public readonly float spacing;
        public readonly float[] h;

        public HeightGrid(int width, int depth, float spacing, int ox = 0, int oz = 0, int fullWidth = -1, int fullDepth = -1)
        {
            this.width = width; this.depth = depth; this.spacing = spacing; this.ox = ox; this.oz = oz;
            this.fullWidth = fullWidth < 0 ? width : fullWidth;
            this.fullDepth = fullDepth < 0 ? depth : fullDepth;
            h = new float[width * depth];
        }

        public float Get(int x, int z) => h[z * width + x];
        public void Set(int x, int z, float v) => h[z * width + x] = v;
        public HeightGrid Copy()
        {
            var c = new HeightGrid(width, depth, spacing, ox, oz, fullWidth, fullDepth);
            Array.Copy(h, c.h, h.Length);
            return c;
        }

        /// <summary>Local position (metres, within this rectangle's own frame) of point (x, z).</summary>
        Vector2 Pos(int x, int z) => new Vector2((ox + x) * spacing, (oz + z) * spacing);

        /// <summary>Grid box (inclusive) of points within <paramref name="radius"/> of a world-local centre, or false.</summary>
        public bool PointsInCircle(Vector2 c, float radius, out int x0, out int z0, out int x1, out int z1)
        {
            x0 = Mathf.Max(0, Mathf.FloorToInt((c.x - radius) / spacing) - ox);
            z0 = Mathf.Max(0, Mathf.FloorToInt((c.y - radius) / spacing) - oz);
            x1 = Mathf.Min(width - 1, Mathf.CeilToInt((c.x + radius) / spacing) - ox);
            z1 = Mathf.Min(depth - 1, Mathf.CeilToInt((c.y + radius) / spacing) - oz);
            return x0 <= x1 && z0 <= z1;
        }

        // ---------- reading and writing a Unity terrain ----------

        public static float Spacing(TerrainData data) => data.size.x / (data.heightmapResolution - 1);

        /// <summary>The rectangle of the terrain's heightmap that a circle (plus <paramref name="margin"/> points) touches.</summary>
        public static HeightGrid Read(TerrainData data, Vector2 centre, float radius, int margin)
        {
            int res = data.heightmapResolution;
            float s = Spacing(data);
            int x0 = Mathf.Clamp(Mathf.FloorToInt((centre.x - radius) / s) - margin, 0, res - 1);
            int z0 = Mathf.Clamp(Mathf.FloorToInt((centre.y - radius) / s) - margin, 0, res - 1);
            int x1 = Mathf.Clamp(Mathf.CeilToInt((centre.x + radius) / s) + margin, 0, res - 1);
            int z1 = Mathf.Clamp(Mathf.CeilToInt((centre.y + radius) / s) + margin, 0, res - 1);
            return ReadRect(data, x0, z0, x1 - x0 + 1, z1 - z0 + 1);
        }

        public static HeightGrid ReadAll(TerrainData data)
        {
            int res = data.heightmapResolution;
            return ReadRect(data, 0, 0, res, res);
        }

        static HeightGrid ReadRect(TerrainData data, int x0, int z0, int w, int d)
        {
            int res = data.heightmapResolution;
            var g = new HeightGrid(w, d, Spacing(data), x0, z0, res, res);
            float[,] n = data.GetHeights(x0, z0, w, d);
            float top = data.size.y;
            for (int z = 0; z < d; z++)
                for (int x = 0; x < w; x++)
                    g.h[z * w + x] = n[z, x] * top;
            return g;
        }

        /// <summary>Writes the rectangle back. Returns how many points hit the top or bottom of the terrain's height range.</summary>
        public int Write(TerrainData data, bool delayLod)
        {
            var n = new float[depth, width];
            float top = data.size.y;
            int clipped = 0;
            for (int z = 0; z < depth; z++)
                for (int x = 0; x < width; x++)
                {
                    float v = h[z * width + x] / top;
                    if (v < 0f || v > 1f) clipped++;
                    n[z, x] = Mathf.Clamp01(v);
                }
            if (delayLod) data.SetHeightsDelayLOD(ox, oz, n);
            else data.SetHeights(ox, oz, n);
            return clipped;
        }

        public void Range(out float lo, out float hi)
        {
            lo = float.MaxValue; hi = float.MinValue;
            foreach (float v in h) { lo = Mathf.Min(lo, v); hi = Mathf.Max(hi, v); }
        }

        // ---------- the sculpt brush ----------

        /// <summary>One step of Raise, Lower, Smooth or Flatten. Returns true if a height changed.</summary>
        public bool Brush(SculptMode mode, SculptFalloff falloff, Vector2 c, float radius, float strength, float dt, float flattenTo)
        {
            if (radius <= 0f || dt <= 0f || !PointsInCircle(c, radius, out int x0, out int z0, out int x1, out int z1))
                return false;
            HeightGrid before = mode == SculptMode.Smooth ? Copy() : null;
            bool changed = false;
            for (int z = z0; z <= z1; z++)
                for (int x = x0; x <= x1; x++)
                {
                    float w = SculptWords.Weight(falloff, Vector2.Distance(Pos(x, z), c) / radius);
                    if (w <= 0f) continue;
                    float v = Get(x, z), blend = Mathf.Min(strength * w * dt, 1f), nv = v;
                    switch (mode)
                    {
                        case SculptMode.Raise: nv = v + strength * w * dt; break;
                        case SculptMode.Lower: nv = v - strength * w * dt; break;
                        case SculptMode.Flatten: nv = v + (flattenTo - v) * blend; break;
                        case SculptMode.Smooth: nv = v + (before.NeighbourAverage(x, z, true) - v) * blend; break;
                    }
                    if (nv != v) { Set(x, z, nv); changed = true; }
                }
            return changed;
        }

        float NeighbourAverage(int x, int z, bool withSelf)
        {
            float sum = 0f, n = 0f;
            for (int dz = -1; dz <= 1; dz++)
                for (int dx = -1; dx <= 1; dx++)
                {
                    if (!withSelf && dx == 0 && dz == 0) continue;
                    int nx = x + dx, nz = z + dz;
                    if (nx < 0 || nz < 0 || nx >= width || nz >= depth) continue;
                    sum += Get(nx, nz); n++;
                }
            return n > 0f ? sum / n : Get(x, z);
        }

        // ---------- ramp ----------

        const float RampFlatShare = 0.6f;

        /// <summary>A straight, even slope between two points (world-local x, height, z). Returns points changed.</summary>
        public int Ramp(Vector3 start, Vector3 end, float halfWidth, SculptFalloff falloff)
        {
            var a = new Vector2(start.x, start.z);
            var b = new Vector2(end.x, end.z);
            Vector2 ab = b - a;
            float len2 = ab.sqrMagnitude;
            if (len2 < 1e-6f || halfWidth <= 0f) return 0;
            Vector2 lo = Vector2.Min(a, b) - Vector2.one * halfWidth, hi = Vector2.Max(a, b) + Vector2.one * halfWidth;
            if (!PointsInCircle((lo + hi) * 0.5f, Mathf.Max(hi.x - lo.x, hi.y - lo.y) * 0.5f, out int x0, out int z0, out int x1, out int z1))
                return 0;
            int changed = 0;
            for (int z = z0; z <= z1; z++)
                for (int x = x0; x <= x1; x++)
                {
                    Vector2 p = Pos(x, z);
                    float t = Vector2.Dot(p - a, ab) / len2;
                    if (t < 0f || t > 1f) continue;
                    float side = (p - (a + ab * t)).magnitude / halfWidth;
                    float edge = Mathf.Max((side - RampFlatShare) / (1f - RampFlatShare), 0f);
                    float w = SculptWords.Weight(falloff, edge);
                    if (w <= 0f) continue;
                    float target = start.y + (end.y - start.y) * t, v = Get(x, z), nv = v + (target - v) * w;
                    if (nv != v) { Set(x, z, nv); changed++; }
                }
            return changed;
        }

        // ---------- hills ----------

        /// <summary>Adds rolling hills, roughly <paramref name="height"/> metres tall. The same seed gives the same hills.</summary>
        public void AddHills(uint seed, float height)
        {
            float baseCell = 48f / spacing;
            for (int z = 0; z < depth; z++)
                for (int x = 0; x < width; x++)
                {
                    float fx = (ox + x) / baseCell, fz = (oz + z) / baseCell, sum = 0f, amp = 1f, freq = 1f, total = 0f;
                    for (uint octave = 0; octave < 4; octave++)
                    {
                        sum += amp * ValueNoise(fx * freq, fz * freq, unchecked(seed + octave * 101u));
                        total += amp; amp *= 0.5f; freq *= 2f;
                    }
                    Set(x, z, Get(x, z) + sum / total * height);
                }
        }

        static float ValueNoise(float x, float z, uint seed)
        {
            float x0 = Mathf.Floor(x), z0 = Mathf.Floor(z);
            float tx = Smooth(x - x0), tz = Smooth(z - z0);
            int ix = (int)x0, iz = (int)z0;
            float c00 = Hash(ix, iz, seed), c10 = Hash(ix + 1, iz, seed), c01 = Hash(ix, iz + 1, seed), c11 = Hash(ix + 1, iz + 1, seed);
            float a = c00 + (c10 - c00) * tx, b = c01 + (c11 - c01) * tx;
            return a + (b - a) * tz;
        }

        static float Smooth(float t) => t * t * (3f - 2f * t);

        static float Hash(int x, int z, uint seed)
        {
            unchecked
            {
                uint v = ((uint)x * 0x27d4eb2du) ^ ((uint)z * 0x165667b1u) ^ seed;
                v ^= v >> 15; v *= 0x85ebca6bu; v ^= v >> 13; v *= 0xc2b2ae35u; v ^= v >> 16;
                return (v & 0x00ffffffu) / (float)0x00ffffff;
            }
        }

        // ---------- erosion ----------

        struct Rng
        {
            uint s;
            public Rng(uint seed) { s = (seed ^ 0x9e3779b9u) | 1u; }
            public float Next()
            {
                uint x = s;
                x ^= x << 13; x ^= x >> 17; x ^= x << 5;
                s = x;
                return (x >> 8) / (float)(1u << 24);
            }
        }

        struct Cell { public int dx, dz; public float w; }

        static Cell[] Kernel(float width)
        {
            float r = Mathf.Max(width * 0.5f, 0.5f);
            int reach = Mathf.CeilToInt(r);
            var cells = new System.Collections.Generic.List<Cell>();
            float total = 0f;
            for (int dz = -reach; dz <= reach; dz++)
                for (int dx = -reach; dx <= reach; dx++)
                {
                    float w = r - Mathf.Sqrt(dx * dx + dz * dz);
                    if (w > 0f) { cells.Add(new Cell { dx = dx, dz = dz, w = w }); total += w; }
                }
            var arr = cells.ToArray();
            for (int i = 0; i < arr.Length; i++) arr[i].w /= total;
            return arr;
        }

        /// <summary>How many points an Erode dab can reach past its circle.</summary>
        public static int ErodeReach(ErosionSettings e, float spacing) => Mathf.CeilToInt(Mathf.Max(e.Clamped().channelWidth / spacing * 0.5f, 0.5f)) + 2;

        public struct ErosionReport { public int drops, spikesFixed, repaired; }

        /// <summary>Erodes all of this grid: crumble steep slopes, run the rain, clean up.</summary>
        public ErosionReport ErodeAll(ErosionSettings settings)
        {
            var p = settings.Clamped();
            float maxSlope = Mathf.Tan(p.crumbleAngle * Mathf.Deg2Rad);
            for (int i = 0; i < 3; i++)
                Crumble(0, 0, width - 1, depth - 1, maxSlope, 0.5f, (x, z) => 1f);
            int drops = (int)(width * depth * 0.5f * Mathf.Max(p.rain, 0f));
            var kernel = Kernel(p.channelWidth / spacing);
            var rng = new Rng((uint)p.seed);
            var before = (float[])h.Clone();
            float sx = (width - 1) * spacing, sz = (depth - 1) * spacing;
            for (int i = 0; i < drops; i++)
            {
                var start = new Vector2(rng.Next() * sx, rng.Next() * sz);
                RunDrop(start, p, kernel, _ => 1f);
            }
            EdgesFollowInside(before, 0, 0, width - 1, depth - 1);
            CleanUp(0, 0, width - 1, depth - 1, p, (x, z) => 1f, out int spikes, out int repaired);
            return new ErosionReport { drops = drops, spikesFixed = spikes, repaired = repaired };
        }

        /// <summary>One step of the Erode brush at a world-local centre. <paramref name="rate"/> is 0..1.</summary>
        public bool ErodeCircle(Vector2 centre, float radius, float rate, ErosionSettings settings, SculptFalloff falloff)
        {
            var p = settings.Clamped();
            if (!PointsInCircle(centre, radius, out int x0, out int z0, out int x1, out int z1)) return false;
            var before = (float[])h.Clone();
            Vector2 origin = new Vector2(ox * spacing, oz * spacing);
            Func<Vector2, float> weight = local => SculptWords.Weight(falloff, Vector2.Distance(local + origin, centre) / radius);
            Func<int, int, float> gridWeight = (x, z) => weight(new Vector2(x * spacing, z * spacing));
            Crumble(x0, z0, x1, z1, Mathf.Tan(p.crumbleAngle * Mathf.Deg2Rad), rate, gridWeight);
            float areaPoints = Mathf.PI * Mathf.Pow(radius / spacing, 2f);
            int drops = Mathf.CeilToInt(areaPoints * rate * p.rain * 0.5f);
            uint seed = unchecked((uint)p.seed ^ (uint)BitConverter.SingleToInt32Bits(centre.x) * 128u ^ (uint)BitConverter.SingleToInt32Bits(centre.y) ^ (uint)BitConverter.SingleToInt32Bits(rate));
            var kernel = Kernel(p.channelWidth / spacing);
            var rng = new Rng(seed);
            Vector2 c = centre - origin;
            for (int i = 0; i < drops; i++)
            {
                float r = radius * Mathf.Sqrt(rng.Next()), a = rng.Next() * Mathf.PI * 2f;
                RunDrop(c + new Vector2(Mathf.Cos(a), Mathf.Sin(a)) * r, p, kernel, weight);
            }
            EdgesFollowInside(before, x0, z0, x1, z1);
            var soft = p.Clamped();
            soft.soften = p.soften * Mathf.Min(rate, 1f);
            CleanUp(x0, z0, x1, z1, soft, gridWeight, out _, out _);
            for (int i = 0; i < h.Length; i++)
                if (h[i] != before[i]) return true;
            return false;
        }

        void Crumble(int x0, int z0, int x1, int z1, float maxSlope, float rate, Func<int, int, float> weight)
        {
            var before = (float[])h.Clone();
            float limit = maxSlope * spacing;
            int[] ndx = { 1, -1, 0, 0 }, ndz = { 0, 0, 1, -1 };
            for (int z = z0; z <= z1; z++)
                for (int x = x0; x <= x1; x++)
                {
                    float w = weight(x, z) * rate;
                    if (w <= 0f) continue;
                    float v = before[z * width + x];
                    for (int k = 0; k < 4; k++)
                    {
                        int nx = x + ndx[k], nz = z + ndz[k];
                        if (nx < 0 || nz < 0 || nx >= width || nz >= depth) continue;
                        float drop = v - before[nz * width + nx];
                        if (drop > limit)
                        {
                            float moved = (drop - limit) * 0.5f * Mathf.Min(w, 1f) * 0.25f;
                            h[z * width + x] -= moved;
                            h[nz * width + nx] += moved;
                        }
                    }
                }
        }

        /// <summary>Points on the terrain's real edge keep their step to the point just inside, so no raised rim forms.</summary>
        void EdgesFollowInside(float[] before, int x0, int z0, int x1, int z1)
        {
            if (fullWidth < 3 || fullDepth < 3) return;
            for (int z = z0; z <= z1; z++)
                for (int x = x0; x <= x1; x++)
                {
                    int gx = ox + x, gz = oz + z;
                    int ix = Mathf.Clamp(gx, 1, fullWidth - 2) - ox, iz = Mathf.Clamp(gz, 1, fullDepth - 2) - oz;
                    if (ix == x && iz == z) continue;
                    if (ix < 0 || iz < 0 || ix >= width || iz >= depth) continue;
                    float step = before[z * width + x] - before[iz * width + ix];
                    Set(x, z, Get(ix, iz) + step);
                }
        }

        const float SpikeLimit = 0.5f;

        void CleanUp(int x0, int z0, int x1, int z1, ErosionSettings p, Func<int, int, float> weight, out int spikes, out int repaired)
        {
            repaired = 0;
            for (int z = z0; z <= z1; z++)
                for (int x = x0; x <= x1; x++)
                    if (float.IsNaN(Get(x, z)) || float.IsInfinity(Get(x, z)))
                    {
                        float sum = 0f, n = 0f;
                        for (int dz = -1; dz <= 1; dz++)
                            for (int dx = -1; dx <= 1; dx++)
                            {
                                int nx = x + dx, nz = z + dz;
                                if ((dx == 0 && dz == 0) || nx < 0 || nz < 0 || nx >= width || nz >= depth) continue;
                                float v = Get(nx, nz);
                                if (!float.IsNaN(v) && !float.IsInfinity(v)) { sum += v; n++; }
                            }
                        Set(x, z, n > 0f ? sum / n : 0f);
                        repaired++;
                    }
            spikes = 0;
            if (p.removeSpikes)
            {
                float tol = SpikeLimit * spacing;
                for (int pass = 0; pass < 64; pass++)
                {
                    int found = spikes;
                    for (int z = z0; z <= z1; z++)
                        for (int x = x0; x <= x1; x++)
                        {
                            if (weight(x, z) <= 0f) continue;
                            if (SpikeFix(x, z, tol, out float fixedH)) { Set(x, z, fixedH); spikes++; }
                        }
                    if (spikes == found) break;
                }
            }
            if (p.soften > 0f)
            {
                var before = Copy();
                for (int z = z0; z <= z1; z++)
                    for (int x = x0; x <= x1; x++)
                    {
                        float w = Mathf.Clamp01(weight(x, z) * p.soften);
                        if (w <= 0f) continue;
                        float v = before.Get(x, z);
                        Set(x, z, v + (before.NeighbourAverage(x, z, true) - v) * w);
                    }
            }
        }

        bool SpikeFix(int x, int z, float tol, out float result)
        {
            float v = Get(x, z), bestOut = 0f;
            result = v;
            bool found = false;
            for (int axis = 0; axis < 2; axis++)
            {
                int dx = axis == 0 ? 1 : 0, dz = axis == 0 ? 0 : 1;
                int ax = x - dx, az = z - dz, bx = x + dx, bz = z + dz;
                if (ax < 0 || az < 0 || bx >= width || bz >= depth) continue;
                float a = Get(ax, az), b = Get(bx, bz), lo = Mathf.Min(a, b), hi = Mathf.Max(a, b);
                float outBy = Mathf.Max(v - hi, lo - v);
                if (outBy > tol && (!found || outBy > bestOut))
                {
                    found = true; bestOut = outBy;
                    result = Mathf.Clamp(v, lo - tol * 0.5f, hi + tol * 0.5f);
                }
            }
            return found;
        }

        void RunDrop(Vector2 start, ErosionSettings p, Cell[] kernel, Func<Vector2, float> weight)
        {
            var max = new Vector2(width - 1, depth - 1);
            Vector2 pos = start / spacing, dir = Vector2.zero;
            float speed = 1f, water = 1f, sediment = 0f;
            for (int step = 0; step < p.dropSteps; step++)
            {
                if (pos.x < 0f || pos.y < 0f || pos.x >= max.x || pos.y >= max.y) return;
                float hh = HeightAndGradient(pos, out Vector2 grad);
                dir = dir * p.straightness - grad * (1f - p.straightness);
                float len = dir.magnitude;
                if (float.IsNaN(len) || len <= 1e-6f) return;
                dir /= len;
                Vector2 old = pos;
                pos += dir;
                if (pos.x < 0f || pos.y < 0f || pos.x >= max.x || pos.y >= max.y) return;
                float dh = HeightAndGradient(pos, out _) - hh;
                float w = weight(old * spacing);
                float capacity = Mathf.Max(-dh, 0.01f) * speed * water * p.carry;
                if (sediment > capacity || dh > 0f)
                {
                    float amount = dh > 0f ? Mathf.Min(dh, sediment) : (sediment - capacity) * p.settling;
                    sediment -= amount;
                    AddBilinear(old, amount * w);
                }
                else
                {
                    float amount = Mathf.Min((capacity - sediment) * p.digging, -dh);
                    sediment += amount;
                    Dig(old, amount * w, kernel);
                }
                speed = Mathf.Min(Mathf.Sqrt(speed * speed + Mathf.Abs(dh) / spacing), 8f);
                water *= 1f - p.drying;
            }
        }

        void Dig(Vector2 pos, float amount, Cell[] kernel)
        {
            if (amount == 0f) return;
            int cx = Mathf.RoundToInt(pos.x), cz = Mathf.RoundToInt(pos.y);
            foreach (var c in kernel)
            {
                int x = cx + c.dx, z = cz + c.dz;
                if (x >= 0 && z >= 0 && x < width && z < depth) h[z * width + x] -= amount * c.w;
            }
        }

        float HeightAndGradient(Vector2 pos, out Vector2 grad)
        {
            int x = (int)pos.x, z = (int)pos.y;
            float tx = pos.x - x, tz = pos.y - z;
            int x1 = Mathf.Min(x + 1, width - 1), z1 = Mathf.Min(z + 1, depth - 1);
            float a = Get(x, z), b = Get(x1, z), c = Get(x, z1), d = Get(x1, z1);
            grad = new Vector2((b - a) * (1f - tz) + (d - c) * tz, (c - a) * (1f - tx) + (d - b) * tx);
            return a * (1f - tx) * (1f - tz) + b * tx * (1f - tz) + c * (1f - tx) * tz + d * tx * tz;
        }

        void AddBilinear(Vector2 pos, float amount)
        {
            if (amount == 0f) return;
            int x = (int)pos.x, z = (int)pos.y;
            float tx = pos.x - x, tz = pos.y - z;
            int x1 = Mathf.Min(x + 1, width - 1), z1 = Mathf.Min(z + 1, depth - 1);
            h[z * width + x] += amount * (1f - tx) * (1f - tz);
            h[z * width + x1] += amount * tx * (1f - tz);
            h[z1 * width + x] += amount * (1f - tx) * tz;
            h[z1 * width + x1] += amount * tx * tz;
        }
    }
}
