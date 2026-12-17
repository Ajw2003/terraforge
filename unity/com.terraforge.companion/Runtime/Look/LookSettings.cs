using System;
using UnityEngine;

namespace TerraForge.Look
{
    /// <summary>
    /// The whole-scene look, the same as TerraForge's tf_look::LookSettings. Field names match
    /// look.json, so JsonUtility reads and writes it directly. Colours are linear RGB as three numbers.
    /// "Reference pixels" are pixels of a picture 1080 pixels high, so lines keep their thickness on
    /// any screen. Shared notes: export-notes.md, "Painted and stylised looks".
    /// </summary>
    [Serializable]
    public class LookSettings
    {
        [Tooltip("Off draws the scene as it is (Natural).")]
        public bool enabled;
        [Tooltip("Light bands: 0 = smooth light, 2 to 6 = flat bands like a cartoon.")]
        [Range(0, 6)] public int light_steps;
        [Tooltip("Band edges: 0 = hard edge, 1 = very soft.")]
        [Range(0f, 1f)] public float step_softness = 0.1f;
        [Tooltip("Shadow colour (linear RGB), painted into the shaded side.")]
        public float[] shadow_tint = { 1f, 1f, 1f };
        [Tooltip("Light colour (linear RGB), painted into the lit side.")]
        public float[] light_tint = { 1f, 1f, 1f };
        [Tooltip("Painted colour: how strongly the two colours above paint the scene.")]
        [Range(0f, 1f)] public float tint_amount;
        [Tooltip("Colour strength: 0 = grey, 1 = as is, up to 1.5 = stronger.")]
        [Range(0f, 1.5f)] public float saturation = 1f;
        [Tooltip("Ink colour (linear RGB) for outlines and hatching.")]
        public float[] ink = { 0.011f, 0.0138f, 0.0436f };
        [Tooltip("Outline width in reference pixels. 0 = no outlines.")]
        [Range(0f, 6f)] public float outline_width;
        [Range(0f, 1f)] public float outline_amount;
        [Tooltip("Lines on folds: also draw lines where a surface folds or creases.")]
        [Range(0f, 1f)] public float crease_lines;
        [Tooltip("Pen lines in the darker parts.")]
        [Range(0f, 1f)] public float hatching;
        [Tooltip("Reference pixels between hatch lines.")]
        [Range(2f, 30f)] public float hatch_spacing = 7f;
        [Tooltip("Hatch line width, as a share of the gap.")]
        [Range(0f, 1f)] public float hatch_width = 0.35f;
        [Tooltip("Hatch angle in degrees.")]
        [Range(0f, 180f)] public float hatch_angle = 45f;
        [Tooltip("Brightness (0 to 1) under which hatch lines start.")]
        [Range(0.05f, 1f)] public float hatch_light = 0.45f;
        [Tooltip("Paper colour (linear RGB).")]
        public float[] paper = { 1f, 0.9222f, 0.7835f };
        [Tooltip("Paper wash: colour gives way to the paper, keeping light and dark.")]
        [Range(0f, 1f)] public float paper_tint;
        [Tooltip("Paper grain.")]
        [Range(0f, 1f)] public float grain;
        [Tooltip("Grain size in reference pixels.")]
        [Range(0.5f, 12f)] public float grain_size = 3f;
        [Tooltip("Sky as paper: the sky fades to plain paper.")]
        [Range(0f, 1f)] public float sky_wash;

        public LookSettings Clone()
        {
            var c = (LookSettings)MemberwiseClone();
            c.shadow_tint = (float[])shadow_tint.Clone();
            c.light_tint = (float[])light_tint.Clone();
            c.ink = (float[])ink.Clone();
            c.paper = (float[])paper.Clone();
            return c;
        }

        /// <summary>Read look.json from TerraForge (File, Export look for Unity).</summary>
        public static LookSettings FromJson(string json)
        {
            var s = new LookSettings();
            JsonUtility.FromJsonOverwrite(json, s);
            return s;
        }

        public string ToJson() => JsonUtility.ToJson(this, true);

        /// <summary>True when the picture needs the look pass drawn over it (lines, paper).</summary>
        public bool NeedsOverlay =>
            enabled && ((outline_width > 0f && outline_amount > 0f) || hatching > 0f
                        || paper_tint > 0f || grain > 0f || sky_wash > 0f);

        /// <summary>
        /// The eight shader values, as tf_look::LookSettings::uniforms. frame.x is left at 0:
        /// the look pass works it out from the screen height.
        /// </summary>
        public Vector4[] Uniforms()
        {
            bool on = enabled;
            return new[]
            {
                new Vector4(on ? 1f : 0f, on ? light_steps : 0f, Mathf.Clamp01(step_softness), Mathf.Clamp((on ? saturation : 1f), 0f, 2f)),
                V(shadow_tint, Mathf.Clamp01((on ? tint_amount : 0f))),
                V(light_tint, Mathf.Clamp01((on ? sky_wash : 0f))),
                V(ink, Mathf.Clamp01((on ? hatching : 0f))),
                new Vector4(Mathf.Max(hatch_spacing, 1f), Mathf.Clamp01(hatch_width), hatch_angle, Mathf.Clamp(hatch_light, 0.01f, 1f)),
                V(paper, Mathf.Clamp01((on ? paper_tint : 0f))),
                new Vector4(Mathf.Clamp01((on ? grain : 0f)), Mathf.Max(grain_size, 0.5f), Mathf.Max(outline_width, 0f), Mathf.Clamp01((on ? outline_amount : 0f))),
                new Vector4(0f, Mathf.Clamp01((on ? crease_lines : 0f)), 0f, 0f),
            };
        }

        static Vector4 V(float[] c, float w) =>
            c != null && c.Length >= 3 ? new Vector4(c[0], c[1], c[2], w) : new Vector4(1f, 1f, 1f, w);
    }
}
