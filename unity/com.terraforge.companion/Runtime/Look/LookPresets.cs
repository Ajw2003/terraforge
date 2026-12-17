// Made by TerraForge from tf_look's LookPreset (crates/tf_look/src/settings.rs).
// A test in tf_look checks that this file still matches. After changing a preset, run
//   TF_UPDATE_UNITY=1 cargo test -p tf_look
// to write it again.
namespace TerraForge.Look
{
    /// <summary>TerraForge's ready-made looks, the same as its Look panel.</summary>
    public enum LookPreset
    {
        Natural,
        InkOnPaper,
        SoftToon,
        Watercolour,
        FlatAndGolden,
        BoldCartoon,
    }

    public static class LookPresets
    {
        public static string Label(LookPreset preset)
        {
            switch (preset)
            {
                case LookPreset.Natural: return @"Natural";
                case LookPreset.InkOnPaper: return @"Ink on paper";
                case LookPreset.SoftToon: return @"Soft toon";
                case LookPreset.Watercolour: return @"Watercolour";
                case LookPreset.FlatAndGolden: return @"Flat and golden";
                case LookPreset.BoldCartoon: return @"Bold cartoon";
                default: return preset.ToString();
            }
        }

        public static string Help(LookPreset preset)
        {
            switch (preset)
            {
                case LookPreset.Natural: return @"No style: the scene as it is lit.";
                case LookPreset.InkOnPaper: return @"Navy ink outlines and pen hatching on cream paper, with light in three flat bands. Uses Rock Skipping's ink and card colours.";
                case LookPreset.SoftToon: return @"Light in soft bands, gentle outlines, warm light and cool shadows.";
                case LookPreset.Watercolour: return @"Soft paint on rough paper: pale colours, faint brown edges and a paper sky.";
                case LookPreset.FlatAndGolden: return @"Rock Skipping's 3D look: smooth light, golden sun, cool blue shadows and rich colour, no lines.";
                case LookPreset.BoldCartoon: return @"Thick black outlines, two hard light bands and strong colour.";
                default: return "";
            }
        }

        /// <summary>A fresh copy of the preset's settings.</summary>
        public static LookSettings Settings(LookPreset preset) => LookSettings.FromJson(Json(preset));

        static string Json(LookPreset preset)
        {
            switch (preset)
            {
                case LookPreset.Natural: return @"{""enabled"":false,""light_steps"":0,""step_softness"":0.1,""shadow_tint"":[1.0,1.0,1.0],""light_tint"":[1.0,1.0,1.0],""tint_amount"":0.0,""saturation"":1.0,""ink"":[0.010979338,0.01378256,0.043598603],""outline_width"":0.0,""outline_amount"":0.0,""crease_lines"":0.0,""hatching"":0.0,""hatch_spacing"":7.0,""hatch_width"":0.35,""hatch_angle"":45.0,""hatch_light"":0.45,""paper"":[1.0,0.92221993,0.7834605],""paper_tint"":0.0,""grain"":0.0,""grain_size"":3.0,""sky_wash"":0.0}";
                case LookPreset.InkOnPaper: return @"{""enabled"":true,""light_steps"":3,""step_softness"":0.08,""shadow_tint"":[0.62,0.66,0.9],""light_tint"":[1.05,1.0,0.9],""tint_amount"":0.5,""saturation"":0.55,""ink"":[0.010979338,0.01378256,0.043598603],""outline_width"":2.0,""outline_amount"":1.0,""crease_lines"":0.5,""hatching"":0.85,""hatch_spacing"":9.0,""hatch_width"":0.35,""hatch_angle"":45.0,""hatch_light"":0.6,""paper"":[1.0,0.92221993,0.7834605],""paper_tint"":0.65,""grain"":0.25,""grain_size"":3.0,""sky_wash"":0.8}";
                case LookPreset.SoftToon: return @"{""enabled"":true,""light_steps"":3,""step_softness"":0.35,""shadow_tint"":[0.7,0.72,0.95],""light_tint"":[1.08,1.0,0.88],""tint_amount"":0.45,""saturation"":1.1,""ink"":[0.010979338,0.01378256,0.043598603],""outline_width"":1.5,""outline_amount"":0.55,""crease_lines"":0.2,""hatching"":0.0,""hatch_spacing"":7.0,""hatch_width"":0.35,""hatch_angle"":45.0,""hatch_light"":0.45,""paper"":[1.0,0.92221993,0.7834605],""paper_tint"":0.0,""grain"":0.05,""grain_size"":3.0,""sky_wash"":0.0}";
                case LookPreset.Watercolour: return @"{""enabled"":true,""light_steps"":4,""step_softness"":0.6,""shadow_tint"":[0.75,0.72,0.9],""light_tint"":[1.05,1.0,0.92],""tint_amount"":0.4,""saturation"":0.8,""ink"":[0.14731899,0.07323897,0.039681915],""outline_width"":1.0,""outline_amount"":0.35,""crease_lines"":0.3,""hatching"":0.0,""hatch_spacing"":7.0,""hatch_width"":0.35,""hatch_angle"":45.0,""hatch_light"":0.45,""paper"":[0.95510465,0.91140765,0.827571],""paper_tint"":0.35,""grain"":0.18,""grain_size"":4.0,""sky_wash"":0.45}";
                case LookPreset.FlatAndGolden: return @"{""enabled"":true,""light_steps"":0,""step_softness"":0.1,""shadow_tint"":[0.7,0.78,1.0],""light_tint"":[1.12,1.0,0.8],""tint_amount"":0.55,""saturation"":1.15,""ink"":[0.010979338,0.01378256,0.043598603],""outline_width"":0.0,""outline_amount"":0.0,""crease_lines"":0.0,""hatching"":0.0,""hatch_spacing"":7.0,""hatch_width"":0.35,""hatch_angle"":45.0,""hatch_light"":0.45,""paper"":[1.0,0.92221993,0.7834605],""paper_tint"":0.0,""grain"":0.0,""grain_size"":3.0,""sky_wash"":0.0}";
                case LookPreset.BoldCartoon: return @"{""enabled"":true,""light_steps"":2,""step_softness"":0.04,""shadow_tint"":[0.75,0.75,0.95],""light_tint"":[1.0,1.0,1.0],""tint_amount"":0.3,""saturation"":1.25,""ink"":[0.01,0.01,0.012],""outline_width"":3.0,""outline_amount"":1.0,""crease_lines"":0.6,""hatching"":0.0,""hatch_spacing"":7.0,""hatch_width"":0.35,""hatch_angle"":45.0,""hatch_light"":0.45,""paper"":[1.0,0.92221993,0.7834605],""paper_tint"":0.0,""grain"":0.0,""grain_size"":3.0,""sky_wash"":0.0}";
                default: return "{}";
            }
        }
    }
}
