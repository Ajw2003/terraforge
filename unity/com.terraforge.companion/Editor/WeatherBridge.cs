using System;
using System.IO;
using System.Reflection;
using UnityEditor;
using UnityEngine;

namespace TerraForge.EditorTools
{
    /// <summary>
    /// Talks to the weather runtime (Runtime/Weather, built by the weather work) by name, so this editor
    /// still compiles while that part is being written. The names are the contract in export-notes.md 0.2.
    /// </summary>
    public static class WeatherBridge
    {
        public const string ComponentTypeName = "TerraForge.TerraForgeWeather";
        public const string PresetsTypeName = "TerraForge.WeatherPresets";
        static readonly string[] Namespaces = { "TerraForge.", "TerraForge.Weather." };

        public static Type ComponentType => Find("TerraForgeWeather");
        public static bool Installed => ComponentType != null;

        static Type Find(string shortName)
        {
            foreach (var asm in AppDomain.CurrentDomain.GetAssemblies())
            {
                if (asm.GetName().Name != "TerraForge.Companion")
                    continue;
                foreach (var ns in Namespaces)
                {
                    Type t = asm.GetType(ns + shortName);
                    if (t != null)
                        return t;
                }
            }
            return null;
        }

        public static Component FindInScene()
        {
            Type t = ComponentType;
            if (t == null)
                return null;
            var all = UnityEngine.Object.FindObjectsByType(t, FindObjectsInactive.Exclude, FindObjectsSortMode.None);
            return all.Length > 0 ? (Component)all[0] : null;
        }

        public static Component AddTo(GameObject go)
        {
            Type t = ComponentType;
            if (t == null)
                return null;
            var existing = go.GetComponent(t);
            return existing != null ? existing : Undo.AddComponent(go, t);
        }

        /// <summary>The WeatherSettings object inside the component (a plain serializable class).</summary>
        public static object Settings(Component weather)
        {
            FieldInfo f = weather.GetType().GetField("settings", BindingFlags.Public | BindingFlags.Instance);
            return f?.GetValue(weather);
        }

        public static void LoadJson(Component weather, string json)
        {
            object settings = Settings(weather);
            if (settings == null)
                return;
            Undo.RecordObject(weather, "Load weather from TerraForge");
            JsonUtility.FromJsonOverwrite(json, settings);
            EditorUtility.SetDirty(weather);
            Refresh(weather);
        }

        /// <summary>Asks the weather to show its new settings now (the runtime's Apply()).</summary>
        public static void Refresh(Component weather)
        {
            if (weather == null)
                return;
            weather.GetType().GetMethod("Apply", BindingFlags.Public | BindingFlags.Instance, null, Type.EmptyTypes, null)
                ?.Invoke(weather, null);
            SceneView.RepaintAll();
        }

        public static string ToJson(Component weather)
        {
            object settings = Settings(weather);
            return settings == null ? null : JsonUtility.ToJson(settings, true);
        }

        public static string[] PresetNames()
        {
            Type t = Find("WeatherPresets");
            var p = t?.GetField("Names", BindingFlags.Public | BindingFlags.Static);
            if (p != null)
                return (string[])p.GetValue(null);
            var prop = t?.GetProperty("Names", BindingFlags.Public | BindingFlags.Static);
            return prop != null ? (string[])prop.GetValue(null) : new string[0];
        }

        public static void ApplyPreset(Component weather, string name)
        {
            Type t = Find("WeatherPresets");
            MethodInfo m = t?.GetMethod("Apply", BindingFlags.Public | BindingFlags.Static);
            object settings = Settings(weather);
            if (m == null || settings == null)
                return;
            Undo.RecordObject(weather, "Weather preset: " + name);
            m.Invoke(null, new[] { settings, (object)name });
            EditorUtility.SetDirty(weather);
            Refresh(weather);
        }

        public static bool HoldStill(Component weather)
        {
            var f = weather.GetType().GetField("holdStill", BindingFlags.Public | BindingFlags.Instance);
            return f != null && (bool)f.GetValue(weather);
        }

        public static void SetHoldStill(Component weather, bool still)
        {
            var f = weather.GetType().GetField("holdStill", BindingFlags.Public | BindingFlags.Instance);
            if (f == null || (bool)f.GetValue(weather) == still)
                return;
            f.SetValue(weather, still);
            EditorUtility.SetDirty(weather);
            Refresh(weather);
        }

        /// <summary>True when the weather in the scene differs from the weather.json on disk.</summary>
        public static bool DiffersFrom(Component weather, string path)
        {
            if (weather == null)
                return false;
            if (path == null || !File.Exists(path))
                return true;
            object onDisk = Activator.CreateInstance(Settings(weather).GetType());
            JsonUtility.FromJsonOverwrite(File.ReadAllText(path), onDisk);
            return JsonUtility.ToJson(onDisk) != JsonUtility.ToJson(Settings(weather));
        }
    }
}
