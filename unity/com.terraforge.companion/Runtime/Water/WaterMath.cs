using System.Collections.Generic;
using UnityEngine;

namespace TerraForge
{
    /// <summary>One Gerstner wave, in TerraForge space.</summary>
    public struct WaterWave
    {
        /// <summary>Unit direction (x, z) the wave travels.</summary>
        public Vector2 dir;
        public float amplitude;
        public float wavelength;
        public float steepness;
        /// <summary>m/s.</summary>
        public float speed;

        public float K => 2f * Mathf.PI / wavelength;
    }

    /// <summary>A place where something hit the water (TerraForge space).</summary>
    public struct WaterImpact
    {
        public Vector3 position;
        /// <summary>0..1.</summary>
        public float strength;
        /// <summary>Seconds from now until it lands.</summary>
        public float delay;
    }

    /// <summary>
    /// Line-by-line port of tf_water's waves.rs and ripples.rs, so waves and rings in Unity
    /// match TerraForge. Keep both in step (docs/WATER.md lists every number).
    /// </summary>
    public static class WaterMath
    {
        public const int WaveCount = 4;
        public const float Gravity = 9.81f;
        public const float WindHeightPerSpeed2 = 0.004f;
        public const float WindHeightMax = 1f;
        public const int MaxRipples = 16;
        public const float RippleSpeed = 0.9f;
        public const float RippleLifetime = 4f;
        public const float RippleWavelength = 0.35f;
        /// <summary>Age a ring is shown at while motion is held still.</summary>
        public const float StillAge = 0.9f;

        // Share of the total height, length, and turn from the main direction (degrees).
        static readonly Vector3[] Share =
        {
            new Vector3(0.45f, 1.00f, 0f),
            new Vector3(0.27f, 0.61f, 27f),
            new Vector3(0.17f, 0.39f, -38f),
            new Vector3(0.11f, 0.24f, 61f),
        };

        /// <summary>
        /// The four waves for a look in this weather. <paramref name="windDir"/> is TerraForge
        /// (x, z). <paramref name="flow"/> is (1, 0) for rivers (waves turn into the local flow
        /// in the shader) and zero for lakes.
        /// </summary>
        public static WaterWave[] Waves(WaterLook look, Vector2 windDir, float windSpeed, Vector2 flow)
        {
            float wind = Mathf.Max(windSpeed, 0f);
            float height = look.wave_height
                + look.wind_response * Mathf.Min(WindHeightPerSpeed2 * wind * wind, WindHeightMax);
            float length = look.wave_length * (1f + look.wind_response * wind / 8f);
            Vector2 main;
            if (flow.sqrMagnitude > 1e-6f) main = flow.normalized;
            else if (wind > 0.1f && windDir.sqrMagnitude > 1e-6f) main = windDir.normalized;
            else main = new Vector2(0.6f, 0.8f);

            var waves = new WaterWave[WaveCount];
            float sumKa = 0f;
            for (int i = 0; i < WaveCount; i++)
            {
                float wavelength = Mathf.Max(length * Share[i].y, 0.05f);
                float a = Share[i].z * Mathf.Deg2Rad;
                float c = Mathf.Cos(a), s = Mathf.Sin(a);
                waves[i] = new WaterWave
                {
                    // glam's Vec2::from_angle(a).rotate(main)
                    dir = new Vector2(c * main.x - s * main.y, s * main.x + c * main.y),
                    amplitude = height * Share[i].x,
                    wavelength = wavelength,
                    speed = Mathf.Sqrt(Gravity * wavelength / (2f * Mathf.PI)),
                };
                sumKa += waves[i].K * waves[i].amplitude;
            }
            float q = sumKa > 1e-6f ? Mathf.Min(look.choppiness, 0.9f / sumKa) : look.choppiness;
            for (int i = 0; i < WaveCount; i++) waves[i].steepness = q;
            return waves;
        }

        /// <summary>The shader's small-wave clock goes back to 0 after this many seconds (tf_water CLOCK_WRAP).</summary>
        public const float ClockWrap = 3600f;
        /// <summary>Seconds before the wrap over which the pattern after it is mixed in (CLOCK_FADE).</summary>
        public const float ClockFade = 8f;

        /// <summary>
        /// The water clock as the shader takes it (tf_water::gpu::water_clock): x the clock wrapped to
        /// <see cref="ClockWrap"/>, y how far into the fade before the wrap.
        /// </summary>
        public static Vector4 WaterClock(float now)
        {
            double w = ClockWrap;
            float t = (float)(((double)now % w + w) % w);
            float x = Mathf.Clamp01((t - (ClockWrap - ClockFade)) / ClockFade);
            return new Vector4(t, x * x * (3f - 2f * x), 0f, 0f);
        }

        /// <summary>
        /// How far each wave has travelled at clock <paramref name="seconds"/>, as an angle 0..2pi
        /// (tf_water BodyUniforms::at). Worked out in double precision: in the shader the number
        /// gets too big for 32 bits after a few hours and the waves break up into blocks. River
        /// waves also travel downstream at <paramref name="flowSpeed"/>.
        /// </summary>
        public static Vector4 WavePhases(WaterWave[] waves, float seconds, bool river, float flowSpeed)
        {
            const double tau = 2.0 * System.Math.PI;
            double t = seconds;
            double flow = river ? flowSpeed : 0.0;
            var phase = Vector4.zero;
            for (int i = 0; i < WaveCount; i++)
            {
                double k = tau / System.Math.Max(waves[i].wavelength, 0.05f);
                double speed = waves[i].speed + flow * waves[i].dir.x;
                double a = k * speed * t % tau;
                phase[i] = (float)(a < 0 ? a + tau : a);
            }
            return phase;
        }

        /// <summary>
        /// How far apart a water mesh's points are (WaterMesh::spacing): the average of each
        /// triangle's two shorter sides, over up to 4096 triangles. Positions are TerraForge x, y, z.
        /// </summary>
        public static float MeshSpacing(float[] positions, int[] indices)
        {
            int tris = indices.Length / 3;
            if (tris == 0) return 0f;
            int stride = (tris + 4095) / 4096;
            double sum = 0;
            int count = 0;
            for (int t = 0; t < tris; t += stride)
            {
                Vector2 P(int k)
                {
                    int v = indices[3 * t + k];
                    return new Vector2(positions[3 * v], positions[3 * v + 2]);
                }
                Vector2 a = P(0), b = P(1), c = P(2);
                float ab = Vector2.Distance(a, b), bc = Vector2.Distance(b, c), ca = Vector2.Distance(c, a);
                float longest = Mathf.Max(ab, Mathf.Max(bc, ca));
                sum += (ab + bc + ca - longest) * 0.5;
                count++;
            }
            return (float)(sum / count);
        }

        /// <summary>Height of one ring at distance d, age seconds after it started (WGSL ripple_height).</summary>
        public static float RingHeight(float d, float age, float strength)
        {
            if (age < 0f || age >= RippleLifetime) return 0f;
            float front = age * RippleSpeed;
            float x = (d - front) / (RippleWavelength * 1.5f);
            float envelope = Mathf.Exp(-x * x);
            float fade = Mathf.Pow(1f - age / RippleLifetime, 2f) / (1f + front * 2f);
            return 0.04f * strength * envelope * fade * Mathf.Cos((d - front) * 2f * Mathf.PI / RippleWavelength);
        }

        /// <summary>
        /// Where a skipping stone touches the water (TerraForge space). Each hop is shorter and
        /// slower; the last touch is the bigger splash where it sinks. A good throw is 10 to 15 m/s.
        /// </summary>
        public static List<WaterImpact> SkipImpacts(Vector3 first, Vector2 dir, float speed, int maxSkips)
        {
            dir = dir.sqrMagnitude > 1e-12f ? dir.normalized : Vector2.right;
            var outList = new List<WaterImpact>();
            var pos = new Vector2(first.x, first.z);
            float v = Mathf.Max(speed, 0f), t = 0f;
            for (int i = 0; i < maxSkips; i++)
            {
                bool last = i + 1 == maxSkips || v < 2f;
                outList.Add(new WaterImpact
                {
                    position = new Vector3(pos.x, first.y, pos.y),
                    strength = last ? 0.8f : 0.25f + 0.03f * Mathf.Min(v, 15f),
                    delay = t,
                });
                if (last) break;
                float air = 2f * (v * 0.2f) / Gravity;
                pos += dir * v * air;
                t += air;
                v *= 0.8f;
            }
            return outList;
        }
    }
}
