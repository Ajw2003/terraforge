using System;
using UnityEngine;

namespace TerraForge.Weather
{
    /// <summary>
    /// Everything set in Sky and weather, the same as TerraForge's WeatherSettings.
    /// Field names match weather.json, so JsonUtility reads and writes it directly.
    /// Amounts are 0 to 1. Compass angles are TerraForge's: 0 = +Z, 90 = +X in TerraForge space.
    /// Shared notes: export-notes.md, section 2.
    /// </summary>
    [Serializable]
    public class WeatherSettings
    {
        [Tooltip("Hours, 0 to 24.")]
        [Range(0f, 24f)] public float time_of_day = 10f;
        [Range(0f, 1f)] public float clouds = 0.4f;
        [Range(0f, 1f)] public float fog = 0.05f;
        [Tooltip("Metres above the fog floor where the fog has thinned to about a third.")]
        [Min(1f)] public float fog_height = 30f;
        [Tooltip("World height in metres where fog is thickest.")]
        public float fog_floor = 0f;
        [Range(0f, 1f)] public float rain = 0f;
        [Tooltip("Snowfall.")]
        [Range(0f, 1f)] public float snow = 0f;
        [Tooltip("Metres per second.")]
        [Min(0f)] public float wind_speed = 4f;
        [Tooltip("Compass degrees the wind comes from (TerraForge's compass).")]
        [Range(0f, 360f)] public float wind_from = 225f;
        [Range(0f, 1f)] public float gusts = 0.3f;
        [Tooltip("When on, wetness and snow on the ground come from rain and snowfall.")]
        public bool ground_follows_weather = true;
        [Range(0f, 1f)] public float wetness = 0f;
        [Range(0f, 1f)] public float snow_cover = 0f;
        [Tooltip("Hours.")]
        [Range(0f, 24f)] public float sunrise = 6f;
        [Tooltip("Hours.")]
        [Range(0f, 24f)] public float sunset = 18f;
        [Tooltip("Degrees above the horizon at midday.")]
        [Range(0f, 90f)] public float highest_sun = 60f;
        [Tooltip("Compass degrees where the sun comes up (TerraForge's compass).")]
        [Range(0f, 360f)] public float sunrise_direction = 90f;

        public WeatherSettings Clone() => (WeatherSettings)MemberwiseClone();

        public static WeatherSettings FromJson(string json)
        {
            var s = new WeatherSettings();
            JsonUtility.FromJsonOverwrite(json, s);
            return s;
        }

        public string ToJson() => JsonUtility.ToJson(this, true);

        /// <summary>
        /// Blend from a to b. t = 0 gives a, 1 gives b. Times and angles go the short way round.
        /// The same as TerraForge's WeatherSettings::lerp, used by the timeline.
        /// </summary>
        public static WeatherSettings Lerp(WeatherSettings a, WeatherSettings b, float t)
        {
            t = Mathf.Clamp01(t);
            float L(float x, float y) => x + (y - x) * t;
            float Wrap(float x, float y, float full)
            {
                float d = Repeat(y - x + full * 0.5f, full) - full * 0.5f;
                return Repeat(x + d * t, full);
            }
            return new WeatherSettings
            {
                time_of_day = Wrap(a.time_of_day, b.time_of_day, 24f),
                clouds = L(a.clouds, b.clouds),
                fog = L(a.fog, b.fog),
                fog_height = L(a.fog_height, b.fog_height),
                fog_floor = L(a.fog_floor, b.fog_floor),
                rain = L(a.rain, b.rain),
                snow = L(a.snow, b.snow),
                wind_speed = L(a.wind_speed, b.wind_speed),
                wind_from = Wrap(a.wind_from, b.wind_from, 360f),
                gusts = L(a.gusts, b.gusts),
                ground_follows_weather = t < 0.5f ? a.ground_follows_weather : b.ground_follows_weather,
                wetness = L(a.wetness, b.wetness),
                snow_cover = L(a.snow_cover, b.snow_cover),
                sunrise = L(a.sunrise, b.sunrise),
                sunset = L(a.sunset, b.sunset),
                highest_sun = L(a.highest_sun, b.highest_sun),
                sunrise_direction = Wrap(a.sunrise_direction, b.sunrise_direction, 360f),
            };
        }

        /// <summary>Rust's rem_euclid: always 0 or more, below full.</summary>
        internal static float Repeat(float x, float full)
        {
            float r = x % full;
            return r < 0f ? r + full : r;
        }
    }
}
