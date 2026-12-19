using System.Collections.Generic;
using UnityEngine;
using TerraForge.Weather;

namespace TerraForge
{
    /// <summary>
    /// Rings on the water where something hits it, for every TerraForge water shader at once.
    /// Call it from game code or effects, for example a rock skip:
    /// <code>TerraForgeRipples.Skip(hitPoint, throwDirection, 12f, 8);</code>
    /// Positions and directions are Unity space. At most 16 rings show at once; the oldest goes.
    /// Same rules as tf_water's Ripples (docs/WATER.md, "Ripples").
    /// </summary>
    public static class TerraForgeRipples
    {
        struct Ring
        {
            public Vector2 center; // TerraForge (x, z)
            public float start;
            public float strength;
        }

        static readonly List<Ring> Rings = new List<Ring>();
        static readonly Vector4[] Gpu = new Vector4[WaterMath.MaxRipples];
        static readonly int RipplesId = Shader.PropertyToID("tf_ripples");
        static readonly int ClockId = Shader.PropertyToID("tf_water_clock");

        /// <summary>The water clock: the weather's clock when TerraForgeWeather runs.</summary>
        public static float Now => TerraForgeWeather.Active != null ? TerraForgeWeather.Active.clock : Time.time;

        /// <summary>True while the weather is held still: rings show frozen.</summary>
        public static bool Still => TerraForgeWeather.Active != null && TerraForgeWeather.Active.holdStill;

        /// <summary>A ring at a Unity position. Strength 0..1; delay in seconds.</summary>
        public static void AddImpact(Vector3 unityPosition, float strength = 1f, float delay = 0f)
        {
            if (strength <= 0f) return;
            if (Rings.Count == WaterMath.MaxRipples)
            {
                int oldest = 0;
                for (int i = 1; i < Rings.Count; i++)
                    if (Rings[i].start < Rings[oldest].start) oldest = i;
                Rings.RemoveAt(oldest);
            }
            Vector3 tf = TerraForgeSpace.FromUnity(unityPosition);
            Rings.Add(new Ring
            {
                center = new Vector2(tf.x, tf.z),
                start = Now + Mathf.Max(delay, 0f),
                strength = Mathf.Min(strength, 1f),
            });
        }

        /// <summary>
        /// A skipping stone: rings along <paramref name="unityDirection"/> from the first touch,
        /// each hop shorter, ending in a bigger splash. Returns the touches (Unity space, with
        /// their delays) so effects can add splashes and sounds at the same places and times.
        /// </summary>
        public static List<WaterImpact> Skip(Vector3 unityFirstTouch, Vector3 unityDirection, float speed = 12f, int maxSkips = 8)
        {
            Vector3 dir = TerraForgeSpace.FromUnity(unityDirection);
            var impacts = WaterMath.SkipImpacts(TerraForgeSpace.FromUnity(unityFirstTouch), new Vector2(dir.x, dir.z), speed, maxSkips);
            for (int i = 0; i < impacts.Count; i++)
            {
                var im = impacts[i];
                im.position = TerraForgeSpace.ToUnity(im.position);
                AddImpact(im.position, im.strength, im.delay);
                impacts[i] = im;
            }
            return impacts;
        }

        public static void Clear() => Rings.Clear();

        /// <summary>Height the rings add at a Unity position, metres. For floating objects.</summary>
        public static float HeightAt(Vector3 unityPosition)
        {
            Vector3 tf = TerraForgeSpace.FromUnity(unityPosition);
            var p = new Vector2(tf.x, tf.z);
            float now = Now, h = 0f;
            foreach (var r in Rings) h += WaterMath.RingHeight(Vector2.Distance(p, r.center), now - r.start, r.strength);
            return h;
        }

        /// <summary>Pass the rings to shaders. TerraForgeWater calls this every frame.</summary>
        public static void Apply()
        {
            float now = Now;
            bool still = Still;
            if (!still) Rings.RemoveAll(r => now - r.start >= WaterMath.RippleLifetime);
            for (int i = 0; i < Gpu.Length; i++)
            {
                Gpu[i] = Vector4.zero;
                if (i >= Rings.Count) continue;
                var r = Rings[i];
                float age = now - r.start;
                if (still) age = WaterMath.StillAge;
                else if (age < 0f || age >= WaterMath.RippleLifetime) continue;
                Gpu[i] = new Vector4(r.center.x, r.center.y, age, r.strength);
            }
            Shader.SetGlobalVectorArray(RipplesId, Gpu);
            Shader.SetGlobalVector(ClockId, WaterMath.WaterClock(now));
        }
    }
}
