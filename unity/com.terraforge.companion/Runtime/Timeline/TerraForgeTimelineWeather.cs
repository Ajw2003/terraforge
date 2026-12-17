using TerraForge.Weather;
using UnityEngine;
using UnityEngine.Playables;

namespace TerraForge
{
    /// <summary>
    /// The Weather track of a TerraForge timeline. The Timeline animates the fields below (named as in
    /// weather.json); while it plays or you scrub it, they are put into the scene's sky and weather for
    /// that frame, with the Timeline time as the weather clock. The weather's own settings are never
    /// changed, so saving back to TerraForge saves the scene's weather, not a frame of the timeline.
    /// </summary>
    [ExecuteAlways]
    [AddComponentMenu("TerraForge/Timeline weather")]
    public class TerraForgeTimelineWeather : MonoBehaviour
    {
        [Tooltip("The sky and weather this track changes.")]
        public TerraForgeWeather weather;

        [Tooltip("The timeline this track belongs to. Its time is the weather clock.")]
        public PlayableDirector director;

        [Tooltip("Turn off to see the scene's own weather while the timeline plays.")]
        public bool drivesWeather = true;

        [Tooltip("Which settings the timeline has curves for. The rest stay as the scene's weather.")]
        public Driven driven = Driven.All;

        // Animated by the Timeline. Names match weather.json (export-notes.md section 2).
        public float time_of_day = 10f;
        public float clouds = 0.4f;
        public float fog = 0.05f;
        public float fog_height = 30f;
        public float rain;
        public float snow;
        public float wind_speed = 4f;
        public float wind_from = 225f;
        public float gusts = 0.3f;

        [System.Flags]
        public enum Driven
        {
            None = 0,
            TimeOfDay = 1, Clouds = 2, Fog = 4, FogHeight = 8, Rain = 16, Snow = 32,
            WindSpeed = 64, WindFrom = 128, Gusts = 256,
            All = 511,
        }

        /// <summary>weather.json field name for each flag, in the order of the flags.</summary>
        public static readonly string[] FieldNames =
            { "time_of_day", "clouds", "fog", "fog_height", "rain", "snow", "wind_speed", "wind_from", "gusts" };

        // Called after the Timeline writes the animated fields (also while scrubbing in the editor).
        void OnDidApplyAnimationProperties() => Drive();

        // After TerraForgeWeather's own Update, so this frame shows the timeline's weather. The
        // director has a graph while it plays, holds its last frame, or is previewed in the Timeline window.
        void LateUpdate()
        {
            if (director != null && director.playableGraph.IsValid())
                Drive();
        }

        /// <summary>Show this frame's timeline weather without changing the weather's saved settings.</summary>
        public void Drive()
        {
            if (!drivesWeather || weather == null || !isActiveAndEnabled)
                return;
            WeatherSettings saved = weather.settings ?? new WeatherSettings();
            float savedClock = weather.clock;
            WeatherSettings frame = saved.Clone();
            Write(frame);
            weather.settings = frame;
            if (director != null)
                weather.clock = (float)director.time;
            try
            {
                weather.Apply();
            }
            finally
            {
                weather.settings = saved;
                weather.clock = savedClock;
            }
        }

        /// <summary>Put the driven values into settings, wrapping time of day into 0..24 and wind direction into 0..360.</summary>
        public void Write(WeatherSettings s)
        {
            if (Has(Driven.TimeOfDay)) s.time_of_day = Mathf.Repeat(time_of_day, 24f);
            if (Has(Driven.Clouds)) s.clouds = Mathf.Clamp01(clouds);
            if (Has(Driven.Fog)) s.fog = Mathf.Clamp01(fog);
            if (Has(Driven.FogHeight)) s.fog_height = Mathf.Max(1f, fog_height);
            if (Has(Driven.Rain)) s.rain = Mathf.Clamp01(rain);
            if (Has(Driven.Snow)) s.snow = Mathf.Clamp01(snow);
            if (Has(Driven.WindSpeed)) s.wind_speed = Mathf.Max(0f, wind_speed);
            if (Has(Driven.WindFrom)) s.wind_from = Mathf.Repeat(wind_from, 360f);
            if (Has(Driven.Gusts)) s.gusts = Mathf.Clamp01(gusts);
        }

        bool Has(Driven d) => (driven & d) != 0;
    }
}
