using System;
using System.Collections.Generic;
using TerraForge.Weather;
using UnityEngine;

namespace TerraForge
{
    /// <summary>
    /// The weather's sound, as in TerraForge: rain, wind, water, birds and insects, each a looping
    /// sound heard everywhere. Every frame it reads the scene's TerraForgeWeather and sets how loud
    /// each one is with the same rules as the app, gliding at most 1 a second so nothing jumps.
    /// Water gets louder near the rivers and lakes listed in <see cref="waterSpots"/>.
    /// Without a TerraForgeWeather in the scene it sounds like a calm, clear day.
    /// </summary>
    [DisallowMultipleComponent]
    [AddComponentMenu("TerraForge/TerraForge Weather Sound")]
    public class TerraForgeWeatherSound : MonoBehaviour
    {
        /// <summary>The layers TerraForge writes, in its order.</summary>
        public static readonly string[] LayerNames = { "rain", "wind", "water", "birds", "insects" };

        [Serializable]
        public class Layer
        {
            [Tooltip("rain, wind, water, birds or insects.")]
            public string layer = "";

            [Tooltip("The looping Audio Source that plays it. Its volume is set every frame.")]
            public AudioSource source;

            [Tooltip("How loud this layer is at its loudest, 0 to 1.")]
            [Range(0f, 1f)] public float volume = 1f;
        }

        [Serializable]
        public class WaterSpot
        {
            [Tooltip("river or lake.")]
            public string kind = "river";

            [Tooltip("Where the water is heard from, in Unity space.")]
            public Vector3 position;
        }

        [Tooltip("Off: every layer fades to silence.")]
        public bool on = true;

        public List<Layer> layers = new List<Layer>();

        [Tooltip("Rivers and lakes the water layer is heard near.")]
        public List<WaterSpot> waterSpots = new List<WaterSpot>();

        [Tooltip("The sound.json this was imported from, so importing it again replaces it.")]
        public string importedFrom = "";

        /// <summary>Metres within which a river or lake can be heard.</summary>
        public const float WaterReach = 60f;

        /// <summary>Volume change per second, at most.</summary>
        public const float Glide = 1f;

        AudioListener listener;
        float listenerLookedFor = -10f;

        void Update()
        {
            float rain = 0f, snow = 0f, day = 1f, windSpeed = 0f, gusts = 0f;
            var weather = TerraForgeWeather.Active;
            if (weather != null)
            {
                WeatherState s = weather.State;
                rain = s.rain;
                snow = s.snow;
                day = s.daylight;
                windSpeed = s.windSpeed;
                gusts = s.gusts;
            }
            float river = float.PositiveInfinity, lake = float.PositiveInfinity;
            if (waterSpots.Count > 0)
            {
                Vector3 ear = Ear();
                foreach (var spot in waterSpots)
                {
                    float d = Vector3.Distance(ear, spot.position);
                    if (spot.kind == "lake") lake = Mathf.Min(lake, d);
                    else river = Mathf.Min(river, d);
                }
            }

            float step = Glide * Time.unscaledDeltaTime;
            foreach (var l in layers)
            {
                if (l.source == null) continue;
                float target = on ? Level(l.layer, rain, snow, day, windSpeed, gusts, river, lake) * Mathf.Clamp01(l.volume) : 0f;
                l.source.volume = Mathf.MoveTowards(l.source.volume, target, step);
            }
        }

        /// <summary>
        /// How loud one layer is, 0 to 1, from the weather: the same rules as TerraForge.
        /// river and lake are the listener's distances in metres to the nearest of each (infinity: none).
        /// </summary>
        public static float Level(string layer, float rainAmount, float snowAmount, float daylight,
            float windSpeed, float gusts, float river, float lake)
        {
            float rain = Mathf.Clamp01(rainAmount);
            float snow = Mathf.Clamp01(snowAmount);
            float day = Mathf.Clamp01(daylight);
            float wind = Mathf.Clamp01(WeatherState.Smoothstep(0.5f, 14f, windSpeed) * (0.75f + 0.25f * Mathf.Clamp01(gusts)));
            switch (layer)
            {
                case "rain": return Mathf.Clamp01(Mathf.Sqrt(rain) * (1f - 0.9f * snow));
                case "wind": return wind;
                case "water": return Mathf.Clamp01(Mathf.Max(Near(river), 0.6f * Near(lake)));
                case "birds": return Mathf.Clamp01(day * day * (1f - rain) * (1f - rain) * (1f - 0.8f * wind) * (1f - 0.6f * snow));
                case "insects": return Mathf.Clamp01((1f - day) * (1f - day) * (1f - snow) * (1f - 0.8f * rain) * (1f - 0.5f * wind));
                default: return 0f;
            }
        }

        /// <summary>How near a river or lake sounds: 1 on top of it, 0 at <see cref="WaterReach"/> or further.</summary>
        static float Near(float distance)
        {
            float k = 1f - Mathf.Clamp01(distance / WaterReach);
            return k * k;
        }

        /// <summary>Where the game hears from: the Audio Listener, looked for at most once a second.</summary>
        Vector3 Ear()
        {
            if ((listener == null || !listener.isActiveAndEnabled) && Time.unscaledTime - listenerLookedFor > 1f)
            {
                listenerLookedFor = Time.unscaledTime;
                listener = null;
                foreach (var l in TerraForgeFind.All<AudioListener>())
                    if (l.isActiveAndEnabled) { listener = l; break; }
            }
            return listener != null ? listener.transform.position : transform.position;
        }
    }
}
