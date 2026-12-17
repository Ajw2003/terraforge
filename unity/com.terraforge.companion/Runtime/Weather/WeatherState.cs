using UnityEngine;

namespace TerraForge.Weather
{
    /// <summary>
    /// The weather worked out for one moment: a line-by-line port of TerraForge's
    /// WeatherState::compute (export-notes.md, section 3). Every vector is in TerraForge space;
    /// use TerraForgeSpace.ToUnity to turn one into Unity space.
    /// </summary>
    public struct WeatherState
    {
        /// <summary>Toward the sun. Below the horizon at night.</summary>
        public Vector3 sunDir;
        /// <summary>Height of the sun above the horizon in degrees (negative at night).</summary>
        public float sunHeight;
        /// <summary>Toward the main light: the sun by day, the moon at night.</summary>
        public Vector3 lightDir;
        /// <summary>Linear RGB.</summary>
        public Vector3 lightColor;
        public Vector3 skyZenith;
        public Vector3 skyHorizon;
        /// <summary>0 at night, 1 in full day.</summary>
        public float daylight;
        public float stars;
        public float clouds;
        public float cloudDarkness;
        /// <summary>Where the cloud pattern has drifted to, in metres (x, z).</summary>
        public Vector2 cloudOffset;
        public Vector3 fogColor;
        /// <summary>Fog density per metre at the fog floor.</summary>
        public float fogDensity;
        public float fogFloor;
        /// <summary>How fast fog thins with height, per metre.</summary>
        public float fogFalloff;
        /// <summary>Fog density per metre everywhere.</summary>
        public float haze;
        /// <summary>Direction the wind blows toward, along the ground (x, z).</summary>
        public Vector2 windDir;
        public float windSpeed;
        public float gusts;
        public float rain;
        public float snow;
        public float wetness;
        public float snowCover;
        /// <summary>Animation clock in seconds.</summary>
        public float seconds;

        static readonly Vector3 DayZenith = new Vector3(0.26f, 0.46f, 0.80f);
        static readonly Vector3 DayHorizon = new Vector3(0.70f, 0.78f, 0.88f);
        static readonly Vector3 GoldZenith = new Vector3(0.30f, 0.36f, 0.60f);
        static readonly Vector3 GoldHorizon = new Vector3(0.95f, 0.62f, 0.40f);
        static readonly Vector3 NightZenith = new Vector3(0.008f, 0.012f, 0.03f);
        static readonly Vector3 NightHorizon = new Vector3(0.03f, 0.04f, 0.07f);
        static readonly Vector3 SunDay = new Vector3(1.0f, 0.96f, 0.90f);
        static readonly Vector3 SunLow = new Vector3(1.0f, 0.60f, 0.34f);
        static readonly Vector3 Moon = new Vector3(0.30f, 0.36f, 0.52f);

        public static float Smoothstep(float e0, float e1, float x)
        {
            float t = Mathf.Clamp01((x - e0) / (e1 - e0));
            return t * t * (3f - 2f * t);
        }

        static Vector3 Mix(Vector3 a, Vector3 b, float t) => a + (b - a) * t;

        /// <summary>Unit vector along the ground for a compass angle: (x, z) in TerraForge space.</summary>
        public static Vector2 CompassDir(float degrees)
        {
            float r = degrees * Mathf.Deg2Rad;
            return new Vector2(Mathf.Sin(r), Mathf.Cos(r));
        }

        public static WeatherState Compute(WeatherSettings s, float seconds)
        {
            SunPosition(s, out Vector3 sunDir, out float sunHeight);
            float clouds = Mathf.Clamp01(s.clouds);
            float rain = Mathf.Clamp01(s.rain);
            float snow = Mathf.Clamp01(s.snow);

            float daylight = Smoothstep(-8f, 4f, sunHeight);
            float golden = 1f - Smoothstep(2f, 25f, sunHeight);
            float dusk = 1f - Smoothstep(-10f, 3f, sunHeight);
            Vector3 zenith = Mix(Mix(DayZenith, GoldZenith, golden), NightZenith, dusk);
            Vector3 horizon = Mix(Mix(DayHorizon, GoldHorizon, golden), NightHorizon, dusk);

            // Thick cloud and falling rain or snow turn the sky grey and darker.
            float overcast = Smoothstep(0.45f, 1f, clouds);
            float storm = Mathf.Max(rain, snow * 0.6f) * clouds;
            Vector3 Grey(Vector3 c)
            {
                float lum = Vector3.Dot(c, new Vector3(0.3f, 0.55f, 0.15f));
                return Mix(c, Vector3.one * (lum * 0.95f), overcast * 0.85f) * (1f - 0.5f * storm);
            }
            zenith = Grey(zenith);
            horizon = Grey(horizon);

            float sunStrength = daylight * (1f - 0.75f * overcast) * (1f - 0.3f * storm);
            Vector3 sunColor = Mix(SunDay, SunLow, golden) * 1.1f * sunStrength;
            Vector3 moonDir = new Vector3(-sunDir.x, Mathf.Max(Mathf.Abs(sunDir.y), 0.25f), -sunDir.z).normalized;
            Vector3 moonColor = Moon * ((1f - daylight) * (1f - 0.7f * overcast) * 0.35f);
            bool sunUp = sunHeight > -2f;

            float fog = Mathf.Clamp01(s.fog);
            Vector3 fogColor = Mix(horizon, Vector3.one * (horizon.magnitude * 0.55f), fog * 0.3f);
            Vector2 windDir = -CompassDir(s.wind_from);
            float windSpeed = Mathf.Max(s.wind_speed, 0f);
            float cloudSpeed = 2f + windSpeed * 1.5f;

            float wetness, snowCover;
            if (s.ground_follows_weather)
            {
                wetness = Mathf.Min(rain * 1.5f + snow * 0.15f, 1f);
                snowCover = Mathf.Min(snow * 1.4f, 1f);
            }
            else
            {
                wetness = Mathf.Clamp01(s.wetness);
                snowCover = Mathf.Clamp01(s.snow_cover);
            }

            float clear = 1f - clouds;
            return new WeatherState
            {
                sunDir = sunDir,
                sunHeight = sunHeight,
                lightDir = sunUp ? sunDir : moonDir,
                lightColor = sunUp ? sunColor : moonColor,
                skyZenith = zenith,
                skyHorizon = horizon,
                daylight = daylight,
                stars = (1f - Smoothstep(-12f, -2f, sunHeight)) * clear * clear,
                clouds = clouds,
                cloudDarkness = Mathf.Min(overcast * 0.5f + storm * 0.5f, 1f),
                cloudOffset = windDir * (cloudSpeed * seconds),
                fogColor = fogColor,
                fogDensity = fog * fog * 0.06f + rain * 0.002f + snow * 0.006f,
                fogFloor = s.fog_floor,
                fogFalloff = 1f / Mathf.Max(s.fog_height, 1f),
                haze = 0.0006f + clouds * 0.0006f + (rain + snow) * 0.001f,
                windDir = windDir,
                windSpeed = windSpeed,
                gusts = Mathf.Clamp01(s.gusts),
                rain = rain,
                snow = snow,
                wetness = wetness,
                snowCover = snowCover,
                seconds = seconds,
            };
        }

        /// <summary>Wind at a TerraForge-space point in m/s (y is 0). Matches wind_at in the shaders.</summary>
        public Vector3 WindAt(Vector3 pos)
        {
            float p = pos.x * windDir.x + pos.z * windDir.y;
            float q = -pos.x * windDir.y + pos.z * windDir.x;
            float travel = p - seconds * (windSpeed * 0.8f + 1f);
            float w = 0.6f * Mathf.Sin(travel * 0.07f + q * 0.013f) + 0.4f * Mathf.Sin(travel * 0.19f - q * 0.05f + 1.7f);
            Vector2 v = windDir * (windSpeed * (1f + gusts * w));
            return new Vector3(v.x, 0f, v.y);
        }

        /// <summary>Sun direction and height in degrees for the time of day.</summary>
        static void SunPosition(WeatherSettings s, out Vector3 dir, out float height)
        {
            float rise = WeatherSettings.Repeat(s.sunrise, 24f);
            float dayLen = Mathf.Clamp(s.sunset - s.sunrise, 1f, 23f);
            float sinceRise = WeatherSettings.Repeat(s.time_of_day - rise, 24f);
            float turn;
            if (sinceRise <= dayLen)
            {
                float f = sinceRise / dayLen;
                height = s.highest_sun * Mathf.Sin(Mathf.PI * f);
                turn = 180f * f;
            }
            else
            {
                float f = (sinceRise - dayLen) / (24f - dayLen);
                height = -30f * Mathf.Sin(Mathf.PI * f);
                turn = 180f + 180f * f;
            }
            Vector2 ground = CompassDir(s.sunrise_direction + turn);
            float r = height * Mathf.Deg2Rad;
            dir = new Vector3(ground.x * Mathf.Cos(r), Mathf.Sin(r), ground.y * Mathf.Cos(r));
        }

        /// <summary>The 11 shader values (export-notes.md, 3.5), in TerraForge space.</summary>
        public WeatherUniforms Uniforms(int rainDrops)
        {
            Vector4 V(Vector3 v, float w) => new Vector4(v.x, v.y, v.z, w);
            return new WeatherUniforms
            {
                sun_dir = V(sunDir, daylight),
                light_dir = V(lightDir, 0f),
                light_color = V(lightColor, 0f),
                sky_zenith = V(skyZenith, stars),
                sky_horizon = V(skyHorizon, 0f),
                clouds = new Vector4(clouds, cloudDarkness, cloudOffset.x, cloudOffset.y),
                fog_color = V(fogColor, haze),
                fog = new Vector4(fogDensity, fogFloor, fogFalloff, 0f),
                wind = new Vector4(windDir.x, windDir.y, windSpeed, gusts),
                precip = new Vector4(rain, snow, wetness, snowCover),
                time = new Vector4(seconds, rainDrops, 0f, 0f),
            };
        }
    }

    /// <summary>The global shader values TerraForge's shaders read, with the same names.</summary>
    public struct WeatherUniforms
    {
        public Vector4 sun_dir, light_dir, light_color, sky_zenith, sky_horizon, clouds, fog_color, fog, wind, precip, time;

        public static readonly string[] Names =
        {
            "sun_dir", "light_dir", "light_color", "sky_zenith", "sky_horizon", "clouds", "fog_color", "fog", "wind",
            "precip", "time",
        };

        public Vector4[] ToArray() =>
            new[] { sun_dir, light_dir, light_color, sky_zenith, sky_horizon, clouds, fog_color, fog, wind, precip, time };
    }
}
