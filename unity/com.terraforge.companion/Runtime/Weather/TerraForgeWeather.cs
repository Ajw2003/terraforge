using UnityEngine;
using UnityEngine.Rendering;

namespace TerraForge.Weather
{
    /// <summary>
    /// Runs TerraForge's sky and weather in a Unity scene, so it looks the same as in TerraForge.
    /// Every frame (edit mode too) it works out the weather from <see cref="settings"/>, sets the
    /// global shader values that TerraForge's shaders read, sets the sky, the sun light and the
    /// ambient light, and draws rain and snow. Put one in a scene.
    /// Shared notes: export-notes.md, "Unity weather package".
    /// </summary>
    [ExecuteAlways]
    [DisallowMultipleComponent]
    [AddComponentMenu("TerraForge/TerraForge Weather")]
    public class TerraForgeWeather : MonoBehaviour
    {
        public const int MaxRainDrops = 12000;
        public const int MaxSnowflakes = 8000;

        [Tooltip("Time of day, clouds, fog, rain, snow and wind. The same as weather.json.")]
        public WeatherSettings settings = new WeatherSettings();

        [Tooltip("Holds clouds, gusts, rain and snow still (Reduce motion, or Still).")]
        public bool holdStill;

        [Tooltip("Draw falling rain and snow. Wet ground, fog and the dark sky show either way.")]
        public bool showRainAndSnow = true;

        [Tooltip("Seconds of weather animation. Moves only while the weather is not held still.")]
        public float clock;

        [Header("Scene")]
        [Tooltip("The directional light to move with the sun and moon. Found by itself if empty.")]
        public Light sun;

        [Tooltip("Use TerraForge's sky as the scene's skybox.")]
        public bool setSkybox = true;

        [Tooltip("Light Unity's own materials with TerraForge's sky colours (trilight ambient).")]
        public bool setAmbient = true;

        [Tooltip("Optional: turn and strengthen a Wind Zone with the wind, for Unity trees and grass.")]
        public WindZone windZone;

        [SerializeField, HideInInspector] Shader skyShader;
        [SerializeField, HideInInspector] Shader precipitationShader;

        Material skyMaterial;
        Material precipitationMaterial;
        double lastTime = -1;
        int rainDrops, snowflakes;

        /// <summary>The weather worked out this frame, in TerraForge space.</summary>
        public WeatherState State { get; private set; }

        /// <summary>The weather that is running, if any.</summary>
        public static TerraForgeWeather Active { get; private set; }

        static readonly int[] Ids = System.Array.ConvertAll(WeatherUniforms.Names, Shader.PropertyToID);

        void Reset()
        {
            FindShaders();
            sun = FindSunLight();
        }

        void OnValidate() => FindShaders();

        void FindShaders()
        {
            if (skyShader == null) skyShader = Shader.Find("TerraForge/Sky");
            if (precipitationShader == null) precipitationShader = Shader.Find("Hidden/TerraForge/Precipitation");
        }

        void OnEnable()
        {
            Active = this;
            FindShaders();
            if (sun == null) sun = FindSunLight();
            RenderPipelineManager.beginCameraRendering += DrawRainAndSnow;
            lastTime = -1;
            Apply();
        }

        void OnDisable()
        {
            RenderPipelineManager.beginCameraRendering -= DrawRainAndSnow;
            if (Active == this) Active = null;
        }

        void OnDestroy()
        {
            DestroyMaterial(ref skyMaterial);
            DestroyMaterial(ref precipitationMaterial);
        }

        void Update()
        {
            double now = Time.realtimeSinceStartupAsDouble;
            if (!holdStill && lastTime >= 0)
            {
                float dt = Application.isPlaying ? Time.deltaTime : (float)(now - lastTime);
                clock += Mathf.Min(dt, 0.1f);
            }
            lastTime = now;
            Apply();
#if UNITY_EDITOR
            // Keep clouds and rain moving in the editor's views.
            if (!Application.isPlaying && !holdStill)
                UnityEditor.EditorApplication.QueuePlayerLoopUpdate();
#endif
        }

        /// <summary>Work out the weather now and pass it to shaders, the sky, the light and the wind.</summary>
        public void Apply()
        {
            if (settings == null) settings = new WeatherSettings();
            State = WeatherState.Compute(settings, clock);
            var s = State;
            rainDrops = showRainAndSnow ? (int)(s.rain * MaxRainDrops) : 0;
            snowflakes = showRainAndSnow ? (int)(s.snow * MaxSnowflakes) : 0;
            SetGlobals(s.Uniforms(rainDrops));

            // TerraForge's shaders do their own fog; Unity's fog would add a second layer.
            // Scene settings are only written when they change, so the scene is not marked unsaved every frame.
            if (RenderSettings.fog) RenderSettings.fog = false;

            if (setSkybox && skyShader != null)
            {
                if (skyMaterial == null) skyMaterial = NewMaterial(skyShader, "TerraForge Sky");
                if (RenderSettings.skybox != skyMaterial) RenderSettings.skybox = skyMaterial;
            }

            if (setAmbient)
            {
                if (RenderSettings.ambientMode != AmbientMode.Trilight) RenderSettings.ambientMode = AmbientMode.Trilight;
                Color sky = ToColor(s.skyZenith * 0.45f);
                Color equator = ToColor((s.skyHorizon + s.skyZenith) * 0.5f * 0.45f);
                Color ground = ToColor(s.skyHorizon * 0.45f);
                if (RenderSettings.ambientSkyColor != sky) RenderSettings.ambientSkyColor = sky;
                if (RenderSettings.ambientEquatorColor != equator) RenderSettings.ambientEquatorColor = equator;
                if (RenderSettings.ambientGroundColor != ground) RenderSettings.ambientGroundColor = ground;
            }

            if (sun != null)
            {
                Vector3 toLight = TerraForgeSpace.ToUnity(s.lightDir);
                if (toLight.sqrMagnitude > 1e-8f)
                {
                    Quaternion r = Quaternion.LookRotation(-toLight.normalized);
                    if (sun.transform.rotation != r) sun.transform.rotation = r;
                }
                float strength = Mathf.Max(s.lightColor.x, Mathf.Max(s.lightColor.y, s.lightColor.z));
                if (sun.intensity != strength) sun.intensity = strength;
                if (strength > 0f)
                {
                    Color c = ToColor(s.lightColor / strength);
                    if (sun.color != c) sun.color = c;
                }
                if (RenderSettings.sun != sun) RenderSettings.sun = sun;
            }

            if (windZone != null)
            {
                Vector3 toward = TerraForgeSpace.ToUnity(new Vector3(s.windDir.x, 0f, s.windDir.y));
                if (toward.sqrMagnitude > 1e-8f) windZone.transform.rotation = Quaternion.LookRotation(toward);
                windZone.mode = WindZoneMode.Directional;
                // Unity's wind has no units; about 10 m/s is a strong breeze for Unity trees.
                windZone.windMain = s.windSpeed / 10f;
                windZone.windTurbulence = s.gusts;
                windZone.windPulseMagnitude = s.gusts * 0.5f;
            }
        }

        /// <summary>Set the global shader values TerraForge's shaders read (TerraForge space).</summary>
        public static void SetGlobals(WeatherUniforms u)
        {
            var values = u.ToArray();
            for (int i = 0; i < values.Length; i++) Shader.SetGlobalVector(Ids[i], values[i]);
        }

        /// <summary>Read weather.json text into the settings and apply it.</summary>
        public void LoadJson(string json)
        {
            settings = WeatherSettings.FromJson(json);
            Apply();
        }

        /// <summary>The settings as weather.json text, for saving back to TerraForge.</summary>
        public string ToJson() => settings.ToJson();

        /// <summary>Wind at a Unity world position, in Unity space, m/s.</summary>
        public Vector3 WindAtUnity(Vector3 unityPosition) =>
            TerraForgeSpace.ToUnity(State.WindAt(TerraForgeSpace.FromUnity(unityPosition)));

        void DrawRainAndSnow(ScriptableRenderContext context, Camera cam)
        {
            int count = rainDrops + snowflakes;
            if (count == 0 || precipitationShader == null) return;
            if (cam.cameraType == CameraType.Preview || cam.cameraType == CameraType.Reflection) return;
            if (precipitationMaterial == null)
                precipitationMaterial = NewMaterial(precipitationShader, "TerraForge Rain and Snow");
            var rp = new RenderParams(precipitationMaterial)
            {
                camera = cam,
                worldBounds = new Bounds(cam.transform.position, Vector3.one * 100f),
                shadowCastingMode = ShadowCastingMode.Off,
                receiveShadows = false,
            };
            Graphics.RenderPrimitives(rp, MeshTopology.Triangles, 6, count);
        }

        static Light FindSunLight()
        {
            if (RenderSettings.sun != null) return RenderSettings.sun;
            var lights = FindObjectsByType<Light>(FindObjectsSortMode.None);
            foreach (var l in lights)
                if (l.type == LightType.Directional) return l;
            return null;
        }

        static Material NewMaterial(Shader shader, string name) =>
            new Material(shader) { name = name, hideFlags = HideFlags.DontSave };

        static void DestroyMaterial(ref Material m)
        {
            if (m == null) return;
            if (Application.isPlaying) Destroy(m);
            else DestroyImmediate(m);
            m = null;
        }

        /// <summary>A linear colour as a Unity Color, which Unity treats as sRGB in Linear colour space.</summary>
        static Color ToColor(Vector3 linear) => new Color(linear.x, linear.y, linear.z).gamma;
    }
}
