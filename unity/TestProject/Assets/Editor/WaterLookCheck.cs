using System;
using System.Collections.Generic;
using System.IO;
using System.Text;
using TerraForge.EditorTools;
using TerraForge.Look;
using UnityEditor;
using UnityEditor.SceneManagement;
using UnityEngine;
using UnityEngine.Rendering;
using UnityEngine.Rendering.Universal;
#if UNITY_6000_0_OR_NEWER
using UnityEngine.Rendering.RenderGraphModule;
#endif

namespace TerraForge.TestProject
{
    /// <summary>
    /// TerraForge > Run water and look check: sets the project up with TerraForge's URP menu item,
    /// builds a small scene from the sample files TerraForge wrote (ground, a lake, a river, weather
    /// and a look), checks every TerraForge shader for errors, and saves one picture per look preset
    /// plus one with the ink water, and report.txt, in CheckResults next to Assets.
    ///
    /// Runs without the menu too, for anyone with a Unity licence:
    ///   Unity -batchmode -projectPath unity/TestProject -executeMethod TerraForge.TestProject.WaterLookCheck.RunBatch
    /// It quits with 1 if anything failed.
    /// </summary>
    public static class WaterLookCheck
    {
        const string Samples = "Assets/TerraForgeSamples";
        const string ScenePath = "Assets/WaterLookCheck.unity";
        const int Width = 1280, Height = 720;

        static readonly string[] ShaderNames =
        {
            "TerraForge/Water", "TerraForge/Look Lit", "Hidden/TerraForge/Look", "TerraForge/Ground",
            "TerraForge/Plants", "TerraForge/Sky", "Hidden/TerraForge/Precipitation",
        };

        static readonly LookPreset[] Looks =
        {
            LookPreset.Natural, LookPreset.InkOnPaper, LookPreset.SoftToon, LookPreset.Watercolour,
            LookPreset.FlatAndGolden, LookPreset.BoldCartoon,
        };

        [MenuItem("TerraForge/Run water and look check", false, 100)]
        static void Menu()
        {
            bool ok = Run(out string folder);
            EditorUtility.RevealInFinder(Path.Combine(folder, "report.txt"));
            EditorUtility.DisplayDialog("Water and look check",
                (ok ? "The check passed." : "The check found problems.") +
                $"\n\nThe pictures and report.txt are in {folder}. Compare them with the pictures in " +
                "the Reference folder next to it. The scene stays open to look around. Open a new scene " +
                "(File > New Scene) before importing a TerraForge scene, so the check's ground isn't in the way.",
                "OK");
        }

        public static void RunBatch()
        {
            bool ok = Run(out _);
            EditorApplication.Exit(ok ? 0 : 1);
        }

        /// <summary>Run the whole check. Returns false if anything failed.</summary>
        public static bool Run(out string folder)
        {
            folder = Path.GetFullPath(Path.Combine(Application.dataPath, "..", "CheckResults"));
            Directory.CreateDirectory(folder);
            var report = new StringBuilder();
            var problems = new List<string>();
            var logged = new List<string>();
            void OnLog(string message, string stack, LogType type)
            {
                if (type == LogType.Error || type == LogType.Exception || type == LogType.Assert ||
                    (type == LogType.Warning && message.Contains("TerraForge")))
                    logged.Add($"{type}: {message.Split('\n')[0]}");
            }
            Application.logMessageReceived += OnLog;
            try
            {
                report.AppendLine("TerraForge water and look check");
                report.AppendLine($"Date: {DateTime.Now:yyyy-MM-dd HH:mm}");
                report.AppendLine($"Unity: {Application.unityVersion}");
                var urp = UnityEditor.PackageManager.PackageInfo.FindForAssembly(typeof(UniversalRenderPipelineAsset).Assembly);
                report.AppendLine($"URP: {(urp != null ? urp.version : "unknown")}");
                report.AppendLine($"Graphics API: {SystemInfo.graphicsDeviceType}");

                // TerraForge's colours are made for a Linear project, like Unity's own URP template.
                if (PlayerSettings.colorSpace != ColorSpace.Linear)
                {
                    PlayerSettings.colorSpace = ColorSpace.Linear;
                    report.AppendLine("Colour space: changed to Linear");
                }
                else report.AppendLine("Colour space: Linear");

                report.AppendLine();
                report.AppendLine("Set up URP for TerraForge:");
                var changes = SetupUrp.Run();
                if (changes.Count == 0) report.AppendLine("  nothing to change");
                foreach (var c in changes) report.AppendLine("  " + c);
                string depth = TerraForgeWater.DepthProblem();
                report.AppendLine(depth == null
                    ? "  Water depth: available before the water draws"
                    : "  Water depth: PROBLEM: " + depth);
                if (depth != null) problems.Add("water depth: " + depth);
                report.AppendLine("  Look feature path: " + LookPath());

                report.AppendLine();
                report.AppendLine("Shaders:");
                foreach (var name in ShaderNames)
                {
                    var shader = Shader.Find(name);
                    string result;
                    if (shader == null) result = "NOT FOUND";
                    else if (ShaderUtil.ShaderHasError(shader)) result = "ERRORS: " + ShaderErrors(shader);
                    else if (!shader.isSupported) result = "not supported on this graphics card";
                    else result = "OK";
                    if (result != "OK") problems.Add($"shader {name}: {result}");
                    report.AppendLine($"  {name}: {result}");
                }

                report.AppendLine();
                report.AppendLine("Pictures:");
                var scene = BuildScene(out var water, out var look, out var weather, out var camera);
                foreach (var preset in Looks)
                {
                    string file = $"{(int)Array.IndexOf(Looks, preset) + 1}-{preset}.png";
                    look.LoadJson(ReadSample($"Looks/{preset}.json"));
                    Render(camera, weather, look, Path.Combine(folder, file));
                    report.AppendLine($"  {file}: {LookPresets.Label(preset)} look, realistic water" +
                                      (look.settings.NeedsOverlay ? "" : " (look pass off)"));
                }
                water.waterJson = AssetDatabase.LoadAssetAtPath<TextAsset>($"{Samples}/water-ink.json");
                water.Build();
                look.LoadJson(ReadSample($"Looks/{LookPreset.InkOnPaper}.json"));
                Render(camera, weather, look, Path.Combine(folder, "7-InkOnPaper-ink-water.png"));
                report.AppendLine("  7-InkOnPaper-ink-water.png: Ink on paper look, ink water");
                EditorSceneManager.SaveScene(scene, ScenePath);
            }
            catch (Exception e)
            {
                problems.Add("the check stopped: " + e.Message);
                Debug.LogException(e);
            }
            finally
            {
                Application.logMessageReceived -= OnLog;
            }

            report.AppendLine();
            report.AppendLine("Errors and TerraForge warnings in the Console during the check:");
            if (logged.Count == 0) report.AppendLine("  none");
            foreach (var l in logged) report.AppendLine("  " + l);
            foreach (var l in logged)
                if (!l.StartsWith("Warning")) problems.Add("Console: " + l);

            report.AppendLine();
            report.AppendLine(problems.Count == 0 ? "Result: PASSED" : "Result: FAILED");
            foreach (var p in problems) report.AppendLine("  " + p);
            report.AppendLine();
            report.AppendLine("Look at the pictures too: compare each with the picture of the same name in " +
                              "unity/TestProject/Reference, which TerraForge rendered from the same scene. " +
                              "docs/UNITY-TESTING.md says what to look for in each.");
            File.WriteAllText(Path.Combine(folder, "report.txt"), report.ToString());
            Debug.Log($"TerraForge water and look check: {(problems.Count == 0 ? "passed" : "FAILED")}. See {folder}/report.txt");
            return problems.Count == 0;
        }

        static string LookPath()
        {
#if UNITY_6000_0_OR_NEWER
            return TerraForge.Look.TerraForgeLookFeature.CompatibilityMode
                ? "Compatibility Mode (render graph off)"
                : "render graph";
#else
            return "URP 14 (no render graph)";
#endif
        }

        static string ShaderErrors(Shader shader)
        {
            var parts = new List<string>();
            foreach (var m in ShaderUtil.GetShaderMessages(shader))
                if (m.severity == UnityEditor.Rendering.ShaderCompilerMessageSeverity.Error)
                    parts.Add($"{m.message} (line {m.line})");
            return parts.Count == 0 ? "see the Console" : string.Join("; ", parts);
        }

        static string ReadSample(string name)
        {
            var asset = AssetDatabase.LoadAssetAtPath<TextAsset>($"{Samples}/{name}");
            if (asset == null) throw new FileNotFoundException($"{Samples}/{name} is missing");
            return asset.text;
        }

        [Serializable]
        class GroundFile
        {
            public int width;
            public int depth;
            public float spacing;
            public float[] heights;
        }

        static UnityEngine.SceneManagement.Scene BuildScene(out TerraForgeWater water, out TerraForgeLook look,
                                                            out TerraForge.Weather.TerraForgeWeather weather,
                                                            out Camera camera)
        {
            var scene = EditorSceneManager.NewScene(NewSceneSetup.EmptyScene, NewSceneMode.Single);

            var sunObj = new GameObject("Sun");
            var sun = sunObj.AddComponent<Light>();
            sun.type = LightType.Directional;
            sun.shadows = LightShadows.Soft;

            var weatherObj = new GameObject("TerraForge Weather");
            weather = weatherObj.AddComponent<TerraForge.Weather.TerraForgeWeather>();
            weather.sun = sun;
            weather.holdStill = true;
            weather.showRainAndSnow = false;

            var ground = new GameObject("Water check ground");
            ground.AddComponent<MeshFilter>().sharedMesh = GroundMesh(out Vector3 centre, out float size);
            // TerraForge/Look Lit, plain colour: lit like a TerraForge object and painted by the look,
            // as in TerraForge's reference pictures (tf_render's unity_reference example).
            var groundMat = new Material(Shader.Find("TerraForge/Look Lit")) { name = "Ground" };
            // tf_water::test_scene::GROUND_COLOR is linear; SetColor takes sRGB in a Linear project.
            groundMat.SetColor("_BaseColor", new Color(0.42f, 0.38f, 0.26f).gamma);
            ground.AddComponent<MeshRenderer>().sharedMaterial = groundMat;

            var waterObj = new GameObject("Water check water");
            water = waterObj.AddComponent<TerraForgeWater>();
            water.waterJson = AssetDatabase.LoadAssetAtPath<TextAsset>($"{Samples}/water.json");
            water.Build();

            var lookObj = new GameObject("TerraForge Look");
            look = lookObj.AddComponent<TerraForgeLook>();

            var camObj = new GameObject("Main Camera") { tag = "MainCamera" };
            camera = camObj.AddComponent<Camera>();
            camObj.AddComponent<UniversalAdditionalCameraData>();
            camera.fieldOfView = 50f;
            camera.nearClipPlane = 0.1f;
            camera.farClipPlane = 500f;
            // From above the river bank, looking over the river to the lake.
            camObj.transform.position = centre + new Vector3(size * 0.05f, size * 0.38f, -size * 0.62f);
            camObj.transform.LookAt(centre + new Vector3(0f, 0f, size * 0.08f));
            return scene;
        }

        /// <summary>The sample ground in Unity space: x flipped and the winding flipped, as TerraForge's exports.</summary>
        static Mesh GroundMesh(out Vector3 centre, out float size)
        {
            var g = JsonUtility.FromJson<GroundFile>(ReadSample("ground.json"));
            var verts = new Vector3[g.width * g.depth];
            for (int z = 0; z < g.depth; z++)
                for (int x = 0; x < g.width; x++)
                    verts[z * g.width + x] = TerraForgeSpace.ToUnity(
                        new Vector3(x * g.spacing, g.heights[z * g.width + x], z * g.spacing));
            var tris = new List<int>();
            for (int z = 0; z + 1 < g.depth; z++)
                for (int x = 0; x + 1 < g.width; x++)
                {
                    int a = z * g.width + x, b = a + 1, c = a + g.width, d = c + 1;
                    // Counter-clockwise from above in TerraForge space is a, c, b; flipped for Unity.
                    tris.AddRange(new[] { a, b, c, b, d, c });
                }
            var mesh = new Mesh { name = "Sample ground", indexFormat = IndexFormat.UInt32 };
            mesh.vertices = verts;
            mesh.triangles = tris.ToArray();
            mesh.RecalculateNormals();
            mesh.RecalculateBounds();
            // Most normals should point up; if not, the winding is wrong.
            if (mesh.normals[g.width * (g.depth / 2) + g.width / 2].y < 0f)
            {
                for (int i = 0; i < tris.Count; i += 3) (tris[i + 1], tris[i + 2]) = (tris[i + 2], tris[i + 1]);
                mesh.triangles = tris.ToArray();
                mesh.RecalculateNormals();
            }
            size = (g.width - 1) * g.spacing;
            centre = mesh.bounds.center;
            centre.y = mesh.bounds.min.y;
            return mesh;
        }

        static void Render(Camera camera, TerraForge.Weather.TerraForgeWeather weather, TerraForgeLook look, string path)
        {
            weather.Apply();
            look.Apply();
            TerraForgeRipples.Apply();
            // The water's look goes on in LateUpdate, which a render from a script doesn't wait for.
            foreach (var body in TerraForgeFind.All<TerraForgeWaterBody>()) body.Apply();
            var rt = RenderTexture.GetTemporary(new RenderTextureDescriptor(Width, Height, RenderTextureFormat.ARGB32, 24)
            {
                sRGB = QualitySettings.activeColorSpace == ColorSpace.Linear,
                msaaSamples = 1,
            });
            var old = RenderTexture.active;
            try
            {
                camera.targetTexture = rt;
                // Twice: the first frame lets URP make its textures and the look settle.
                camera.Render();
                camera.Render();
                RenderTexture.active = rt;
                var tex = new Texture2D(Width, Height, TextureFormat.RGB24, false);
                tex.ReadPixels(new Rect(0, 0, Width, Height), 0, 0);
                tex.Apply();
                File.WriteAllBytes(path, tex.EncodeToPNG());
                UnityEngine.Object.DestroyImmediate(tex);
            }
            finally
            {
                camera.targetTexture = null;
                RenderTexture.active = old;
                RenderTexture.ReleaseTemporary(rt);
            }
        }
    }
}
