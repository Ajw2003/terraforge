using System;

namespace TerraForge.Weather
{
    /// <summary>
    /// Ready-made weathers and times of day, the same as TerraForge's presets (export-notes.md, 2.2).
    /// A weather preset keeps the time of day, sun path and wind direction, and changes the rest.
    /// </summary>
    public static class WeatherPresets
    {
        public static readonly string[] Names =
        {
            "Clear", "Some clouds", "Overcast", "Foggy", "Light rain", "Storm", "Light snow", "Blizzard",
        };

        public static readonly string[] Help =
        {
            "Blue sky, almost no clouds, light wind.",
            "Scattered clouds and a light breeze.",
            "Grey sky fully covered by cloud, soft light.",
            "Thick fog lying low over the ground, almost no wind.",
            "Grey sky, steady light rain, wet ground.",
            "Heavy rain, dark sky and strong gusting wind.",
            "Slow falling snow that settles on the ground.",
            "Heavy snow, thick air and strong wind.",
        };

        // clouds, fog, fog height m, rain, snow, wind m/s, gusts
        static readonly float[][] Values =
        {
            new[] { 0.05f, 0.0f, 30f, 0.0f, 0.0f, 2.0f, 0.2f },
            new[] { 0.4f, 0.05f, 30f, 0.0f, 0.0f, 4.0f, 0.3f },
            new[] { 0.9f, 0.15f, 40f, 0.0f, 0.0f, 5.0f, 0.3f },
            new[] { 0.6f, 0.7f, 20f, 0.0f, 0.0f, 0.5f, 0.1f },
            new[] { 0.85f, 0.2f, 40f, 0.35f, 0.0f, 5.0f, 0.4f },
            new[] { 1.0f, 0.3f, 60f, 1.0f, 0.0f, 16.0f, 0.8f },
            new[] { 0.8f, 0.2f, 40f, 0.0f, 0.35f, 3.0f, 0.3f },
            new[] { 1.0f, 0.5f, 60f, 0.0f, 1.0f, 18.0f, 0.7f },
        };

        public static void Apply(WeatherSettings s, string name)
        {
            int i = Array.IndexOf(Names, name);
            if (i < 0) throw new ArgumentException($"No weather preset called \"{name}\".", nameof(name));
            var v = Values[i];
            s.clouds = v[0];
            s.fog = v[1];
            s.fog_height = v[2];
            s.rain = v[3];
            s.snow = v[4];
            s.wind_speed = v[5];
            s.gusts = v[6];
            s.ground_follows_weather = true;
        }

        /// <summary>The preset these settings match, or null.</summary>
        public static string Matching(WeatherSettings s)
        {
            foreach (var name in Names)
            {
                var t = s.Clone();
                Apply(t, name);
                if (Same(t, s)) return name;
            }
            return null;
        }

        static bool Same(WeatherSettings a, WeatherSettings b) =>
            a.clouds == b.clouds && a.fog == b.fog && a.fog_height == b.fog_height && a.rain == b.rain
            && a.snow == b.snow && a.wind_speed == b.wind_speed && a.gusts == b.gusts
            && a.ground_follows_weather == b.ground_follows_weather;

        public static readonly string[] TimeNames = { "Dawn", "Morning", "Midday", "Afternoon", "Sunset", "Night" };

        /// <summary>Hours for a time preset, worked out from the sunrise and sunset times.</summary>
        public static float TimeHour(WeatherSettings s, string name)
        {
            float day = Math.Max(s.sunset - s.sunrise, 1f);
            float h = name switch
            {
                "Dawn" => s.sunrise + 0.4f,
                "Morning" => s.sunrise + day * 0.25f,
                "Midday" => s.sunrise + day * 0.5f,
                "Afternoon" => s.sunrise + day * 0.75f,
                "Sunset" => s.sunset - 0.3f,
                "Night" => s.sunset + (24f - day) * 0.5f,
                _ => throw new ArgumentException($"No time preset called \"{name}\".", nameof(name)),
            };
            return WeatherSettings.Repeat(h, 24f);
        }
    }
}
