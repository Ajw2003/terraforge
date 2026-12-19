using UnityEngine;
using TerraForge.Weather;

namespace TerraForge
{
    /// <summary>
    /// One lake or river. Change its look here; the waves follow the weather's wind every frame.
    /// </summary>
    [ExecuteAlways]
    [RequireComponent(typeof(MeshRenderer))]
    public class TerraForgeWaterBody : MonoBehaviour
    {
        public WaterLook look = new WaterLook();
        public bool isRiver;
        [HideInInspector] public long id;
        /// <summary>How far apart the mesh's points are (m); waves too short for it are left out of its shape.</summary>
        [HideInInspector] public float meshSpacing;

        static readonly int Shallow = Shader.PropertyToID("_Shallow");
        static readonly int Deep = Shader.PropertyToID("_Deep");
        static readonly int Params = Shader.PropertyToID("_Params");
        static readonly int Ink = Shader.PropertyToID("_Ink");
        static readonly int InkColor = Shader.PropertyToID("_InkColor");
        static readonly int Paper = Shader.PropertyToID("_Paper");
        static readonly int WaveSpeed = Shader.PropertyToID("_WaveSpeed");
        static readonly int WaveShape = Shader.PropertyToID("_WaveShape");
        static readonly int WavePhase = Shader.PropertyToID("_WavePhase");
        static readonly int[] WaveIds =
        {
            Shader.PropertyToID("_Wave0"), Shader.PropertyToID("_Wave1"),
            Shader.PropertyToID("_Wave2"), Shader.PropertyToID("_Wave3"),
        };

        MaterialPropertyBlock block;
        MeshRenderer meshRenderer;

        void OnEnable() => Apply();

        void LateUpdate() => Apply();

        /// <summary>
        /// Send this body's look and the weather's waves to its material. Runs every frame; call it
        /// after changing <see cref="look"/> from a script to see the change before the next frame.
        /// </summary>
        public void Apply()
        {
            if (meshRenderer == null) meshRenderer = GetComponent<MeshRenderer>();
            if (block == null) block = new MaterialPropertyBlock();
            Vector2 windDir = new Vector2(0f, 1f);
            float windSpeed = 0f;
            var weather = TerraForgeWeather.Active;
            if (weather != null)
            {
                windDir = weather.State.windDir;
                windSpeed = weather.State.windSpeed;
            }
            var waves = WaterMath.Waves(look, windDir, windSpeed, isRiver ? Vector2.right : Vector2.zero);
            meshRenderer.GetPropertyBlock(block);
            block.SetVector(Shallow, WaterLook.Rgb(look.shallow_color, Mathf.Max(look.clearness, 0.1f)));
            block.SetVector(Deep, WaterLook.Rgb(look.deep_color, look.foam));
            block.SetVector(Params, new Vector4(look.foam_width, look.reflections, look.refraction, look.ripples));
            block.SetVector(Ink, new Vector4(look.IsInk ? 1f : 0f, look.ink_lines, Mathf.Clamp(look.ink_tones, 2, 8), look.flow_speed));
            block.SetVector(InkColor, WaterLook.Rgb(look.ink_color, 1f));
            block.SetVector(Paper, WaterLook.Rgb(look.paper_color, 1f));
            var speeds = Vector4.zero;
            for (int i = 0; i < WaterMath.WaveCount; i++)
            {
                var w = waves[i];
                block.SetVector(WaveIds[i], new Vector4(w.dir.x, w.dir.y, w.amplitude, w.wavelength));
                speeds[i] = w.speed;
            }
            block.SetVector(WaveSpeed, speeds);
            block.SetVector(WaveShape, new Vector4(waves[0].steepness, meshSpacing, 0f, 0f));
            block.SetVector(WavePhase, WaterMath.WavePhases(waves, TerraForgeRipples.Now, isRiver, look.flow_speed));
            meshRenderer.SetPropertyBlock(block);
        }
    }
}
