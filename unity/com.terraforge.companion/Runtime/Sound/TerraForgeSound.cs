using System.Collections.Generic;
using UnityEngine;

namespace TerraForge
{
    /// <summary>
    /// A sound placed in a TerraForge scene (sound.json, docs/design/2026-12-19-scene-sound-design.md 5.9).
    /// Holds TerraForge's numbers for it; <see cref="Apply"/> sets up the Audio Source beside it so it
    /// fades with distance the way TerraForge's does: full loudness within <see cref="near"/>, then
    /// down to silence at <see cref="far"/>.
    /// </summary>
    [DisallowMultipleComponent]
    [RequireComponent(typeof(AudioSource))]
    [AddComponentMenu("TerraForge/TerraForge Sound")]
    public class TerraForgeSound : MonoBehaviour
    {
        [Tooltip("TerraForge's number for this sound. It never changes.")]
        public long id;

        [Tooltip("The sound file, as sound.json names it (relative to sound.json).")]
        public string file = "";

        [Tooltip("How loud it is, 0 to 1.")]
        [Range(0f, 1f)] public float volume = 1f;

        [Tooltip("Within this many metres it plays at full loudness.")]
        [Min(0f)] public float near = 1f;

        [Tooltip("Past this many metres it can't be heard.")]
        [Min(0.01f)] public float far = 20f;

        [Tooltip("Plays over and over from the start of the game.")]
        public bool loop = true;

        [Tooltip("TerraForge's fade: each point is (distance in metres, loudness 0 to 1). Empty: worked out from Near and Far.")]
        public Vector2[] curve = new Vector2[0];

        /// <summary>TerraForge's fade at a distance: 1 within near, then (1 - t)^2 down to 0 at far.</summary>
        public static float Fade(float distance, float near, float far)
        {
            if (distance <= near) return 1f;
            float t = Mathf.Clamp01((distance - near) / Mathf.Max(far - near, 1e-4f));
            return (1f - t) * (1f - t);
        }

        /// <summary>
        /// The fade as a Unity custom rolloff curve: x is distance / far (Unity's Max Distance), y is
        /// loudness. Straight lines between TerraForge's points, as TerraForge reads its own table.
        /// </summary>
        public AnimationCurve RolloffCurve()
        {
            float f = Mathf.Max(far, 0.01f);
            var points = new List<Vector2>();
            if (curve != null && curve.Length >= 2)
            {
                foreach (var p in curve)
                    points.Add(new Vector2(Mathf.Clamp01(p.x / f), Mathf.Clamp01(p.y)));
            }
            else
            {
                const int steps = 32;
                for (int i = 0; i <= steps; i++)
                    points.Add(new Vector2(i / (float)steps, Fade(f * i / steps, near, f)));
            }
            points.Sort((a, b) => a.x.CompareTo(b.x));
            // A curve can't hold two keys at the same distance.
            var kept = new List<Vector2>();
            foreach (var p in points)
                if (kept.Count == 0 || p.x > kept[kept.Count - 1].x + 1e-5f)
                    kept.Add(p);
            if (kept[0].x > 0f) kept.Insert(0, new Vector2(0f, kept[0].y));
            if (kept[kept.Count - 1].x < 1f) kept.Add(new Vector2(1f, 0f));

            var keys = new Keyframe[kept.Count];
            for (int i = 0; i < kept.Count; i++)
            {
                float inSlope = i > 0 ? Slope(kept[i - 1], kept[i]) : 0f;
                float outSlope = i + 1 < kept.Count ? Slope(kept[i], kept[i + 1]) : 0f;
                keys[i] = new Keyframe(kept[i].x, kept[i].y, inSlope, outSlope);
            }
            return new AnimationCurve(keys);
        }

        static float Slope(Vector2 a, Vector2 b) => (b.y - a.y) / Mathf.Max(b.x - a.x, 1e-5f);

        /// <summary>Sets up the Audio Source from these settings (the clip stays as it is).</summary>
        [ContextMenu("Set up the Audio Source again")]
        public void Apply()
        {
            var source = GetComponent<AudioSource>();
            source.volume = Mathf.Clamp01(volume);
            source.loop = loop;
            source.playOnAwake = loop;
            source.spatialBlend = 1f;
            source.dopplerLevel = 0f;
            source.rolloffMode = AudioRolloffMode.Custom;
            // Min first to 0, so Unity never sees max below min while they change.
            source.minDistance = 0f;
            source.maxDistance = Mathf.Max(far, 0.01f);
            source.minDistance = Mathf.Clamp(near, 0f, source.maxDistance);
            source.SetCustomCurve(AudioSourceCurveType.CustomRolloff, RolloffCurve());
        }
    }
}
