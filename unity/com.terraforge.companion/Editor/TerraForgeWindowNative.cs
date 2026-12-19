using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using TerraForge.Look;
using UnityEditor;
using UnityEditor.UIElements;
using UnityEngine;
using UnityEngine.Rendering;
using UnityEngine.UIElements;

namespace TerraForge.EditorTools
{
    /// <summary>
    /// The pages rebuilt in UI Toolkit: Start here, Sky and weather, Painted look, Glossary,
    /// Keyboard shortcuts and Settings. Each follows the app's Inspector rule: what you need now at
    /// the top, the rest in sections with an icon, a colour and a summary of the current state.
    /// </summary>
    public partial class TerraForgeWindow
    {
        /// <summary>Builds the page shown now again (after a change that alters what it shows).</summary>
        void RebuildPage()
        {
            if (pageBody == null) return;
            pageSignature = PageSignature();
            pageBody.Clear();
            pageBody.Add(BuildPage());
        }

        // ---------- Start here ----------

        string StartSignature()
        {
            var urp = GraphicsSettings.currentRenderPipeline as UnityEngine.Rendering.Universal.UniversalRenderPipelineAsset;
            return string.Join("|", urp != null, PlayerSettings.colorSpace,
                urp != null ? TerraForgeWater.DepthProblem() : "-", urp != null && SetupUrp.LookFeatureMissing(),
                HasType("GLTFast.GltfImport"), HasType("UnityEditor.U2D.Sprites.SpriteDataProviderFactories"),
                TerraForgeFind.All<TerraForgeScene>().Length, WeatherBridge.Installed && WeatherBridge.FindInScene() != null,
                TerraForgeFind.All<TerraForgeWater>().Length, TerraForgeFind.All<TerraForgeLook>().Length,
                TerraForgeFind.All<TerraForgeSound>().Length + TerraForgeFind.All<TerraForgeWeatherSound>().Length);
        }

        VisualElement StartPage()
        {
            var p = TfUi.Pal;
            var page = new VisualElement();
            TerraForgeScene scene = CurrentScene();

            page.Add(TfUi.Text("TerraForge Companion brings what you make in TerraForge into Unity so it looks the same, "
                + "and lets you keep editing it here: the ground, objects, plants, sky and weather, water, painted looks, "
                + "particle effects, pictures and models. Each job has a page on the left, with its steps at the top.", TfUi.BodySize, p.text2));
            page.Add(TfUi.Space(10));

            // Sample scene.
            var sample = TfUi.Card();
            var sampleRow = new VisualElement { style = { flexDirection = FlexDirection.Row, alignItems = Align.Center } };
            var sampleIcon = new TfIconElement(TfIcon.Terrain, TfTheme.KindColour(TfKind.Start, p.dark), 28f);
            sampleIcon.style.marginRight = 12f;
            sampleRow.Add(sampleIcon);
            var sampleText = new VisualElement { style = { flexGrow = 1, flexShrink = 1 } };
            sampleText.Add(TfUi.Text("Try it with the sample scene", TfUi.HeadingSize - 1f, p.text, bold: true));
            sampleText.Add(TfUi.Hint(scene == null
                ? "No TerraForge export yet? A small sample comes with this package: a hill, rocks, bushes, grass, flowers, a tall red post and morning weather."
                : "A small TerraForge export to practise on. Importing it replaces the TerraForge scene in the open Unity scene."));
            sampleRow.Add(sampleText);
            var sampleButton = TfUi.Button(scene == null ? "Import the sample scene" : "Import it again",
                "Copies the sample into Assets/Samples/TerraForge Companion and imports it into the open Unity scene. Edit > Undo takes the import back.",
                () => status = ImportSampleScene(), scene == null ? TfButtonStyle.Primary : TfButtonStyle.Normal);
            sampleButton.style.marginLeft = 12f;
            sampleButton.style.flexShrink = 0;
            sampleRow.Add(sampleButton);
            sample.Add(sampleRow);
            page.Add(sample);

            // Project checks.
            page.Add(TfUi.Heading("Is this project ready?"));
            var checks = TfUi.Card();
            var urp = GraphicsSettings.currentRenderPipeline as UnityEngine.Rendering.Universal.UniversalRenderPipelineAsset;
            checks.Add(TfUi.CheckRow(urp != null, false, "Uses the Universal Render Pipeline (URP)",
                urp != null ? "URP asset: " + urp.name : "TerraForge's shaders need URP. Set up URP makes a URP asset and uses it.",
                TfUi.Button("Set up URP", "Makes a URP asset with the settings TerraForge needs and uses it. Edit > Undo takes it back.", RunSetupAndRefresh, TfButtonStyle.Primary)));
            bool linear = PlayerSettings.colorSpace == ColorSpace.Linear;
            checks.Add(TfUi.CheckRow(linear, false, "Colour space is Linear",
                linear ? "Colours match TerraForge." : "In Gamma, every colour comes out wrong.",
                TfUi.Button("Use Linear", "Sets Project Settings > Player > Color Space to Linear. Unity then imports the textures again.", () => { UseLinear(); RebuildPage(); })));
            if (urp != null)
            {
                string depth = TerraForgeWater.DepthProblem();
                checks.Add(TfUi.CheckRow(depth == null, false, "Water can see the ground under it",
                    depth == null ? "Depth Texture and Opaque Texture are on." : depth,
                    TfUi.Button("Fix", "Turns on Depth Texture and Opaque Texture and copies depth after opaque objects. Edit > Undo takes it back.", RunSetupAndRefresh)));
                bool feature = !SetupUrp.LookFeatureMissing();
                checks.Add(TfUi.CheckRow(feature, false, "Painted looks can draw",
                    feature ? "The TerraForge Look renderer feature is on." : "The URP renderer has no TerraForge Look feature yet.",
                    TfUi.Button("Fix", "Adds the TerraForge Look renderer feature to the URP renderer. Edit > Undo takes it back.", RunSetupAndRefresh)));
            }
            bool gltf = HasType("GLTFast.GltfImport");
            checks.Add(TfUi.CheckRow(gltf, true, "glTFast is installed (for real models)",
                gltf ? "Trees, rocks, characters and Library models come in as real meshes." : "Without it, objects come in as simple stand-in shapes.",
                TfUi.Button("Install", "Adds the glTFast package (com.unity.cloud.gltfast) with the Package Manager.", () => AddPackage("com.unity.cloud.gltfast"))));
            bool sprite = HasType("UnityEditor.U2D.Sprites.SpriteDataProviderFactories");
            checks.Add(TfUi.CheckRow(sprite, true, "2D Sprite is installed (for sprite sheets)",
                sprite ? "Sprite sheets from TerraForge are cut into frames." : "Without it, a sprite sheet comes in as one picture.",
                TfUi.Button("Install", "Adds the 2D Sprite package (com.unity.2d.sprite) with the Package Manager.", () => AddPackage("com.unity.2d.sprite"))));
            page.Add(checks);

            // What the scene has.
            page.Add(TfUi.Heading("What is in this Unity scene"));
            var parts = TfUi.Card();
            parts.Add(SceneRow(scene != null, "TerraForge ground, objects and plants", Page.Scene));
            parts.Add(SceneRow(WeatherBridge.Installed && WeatherBridge.FindInScene() != null, "Sky and weather", Page.SkyAndWeather));
            parts.Add(SceneRow(TerraForgeFind.All<TerraForgeWater>().Length > 0, "Lakes and rivers", Page.Water));
            parts.Add(SceneRow(TerraForgeFind.All<TerraForgeLook>().Length > 0, "Painted look", Page.Look));
            parts.Add(SceneRow(TerraForgeFind.All<TerraForgeSound>().Length + TerraForgeFind.All<TerraForgeWeatherSound>().Length > 0, "Sound", Page.Sound));
            page.Add(parts);

            // Jobs.
            page.Add(TfUi.Heading("What do you want to do?"));
            var jobs = new VisualElement { style = { flexDirection = FlexDirection.Row, flexWrap = Wrap.Wrap } };
            void Job(Page go, string title, string detail)
            {
                var info = Info(go);
                jobs.Add(TfUi.JobTile(info.icon, info.kind, title, detail, () => GoTo(go)));
            }
            Job(Page.Scene, "Bring a TerraForge scene into Unity", "Ground, objects, plants and weather from an export folder.");
            Job(Page.SkyAndWeather, "Change the sky and weather", "Time of day, clouds, fog, rain, snow and wind.");
            Job(Page.Water, "Add lakes and rivers", "Water from TerraForge's water.json.");
            Job(Page.Look, "Give the scene a painted look", "Ink on paper, Soft toon, Watercolour and more.");
            Job(Page.Objects, "Spread trees and rocks", "A brush that places objects on the ground.");
            Job(Page.Plants, "Paint grass and plants", "A brush that paints how thick plants grow.");
            Job(Page.GroundPaint, "Paint the ground", "A brush for grass, dirt and rock colours.");
            Job(Page.Effects, "Make a particle effect", "Sparks, smoke and splashes, ready-made or from the Effects tab.");
            Job(Page.Sound, "Bring in sound", "Placed sounds and the weather's sound from sound.json.");
            Job(Page.Pictures, "Bring in pictures and sprite sheets", "From TerraForge's Render images tool.");
            Job(Page.Library, "Bring in models from the Library", "Prefabs with detail levels, from Send to Unity.");
            page.Add(jobs);
            return page;
        }

        VisualElement SceneRow(bool has, string label, Page go)
        {
            var row = TfUi.CheckRow(has, true, label, has ? "In the open scene." : "Not in the open scene yet.");
            var button = TfUi.Button(has ? "Open" : "Add", $"Go to the {Info(go).label} page.", () => GoTo(go), TfButtonStyle.Quiet);
            button.style.marginLeft = 10f;
            button.style.flexShrink = 0;
            row.Add(button);
            return row;
        }

        void RunSetupAndRefresh()
        {
            RunSetup();
            RebuildPage();
        }

        // ---------- Sky and weather ----------

        string WeatherSignature()
        {
            if (!WeatherBridge.Installed) return "none";
            var w = WeatherBridge.FindInScene();
            return w == null ? "missing" : w.GetHashCode().ToString() + "|" + ReduceMotion;
        }

        VisualElement WeatherPage()
        {
            var p = TfUi.Pal;
            var page = new VisualElement();
            if (!WeatherBridge.Installed)
            {
                page.Add(TfUi.Notice("The sky and weather part of this package is not installed yet. It comes in its own update.", TfNotice.Warning));
                return page;
            }
            Component weather = WeatherBridge.FindInScene();
            if (weather == null)
            {
                var card = TfUi.Card();
                card.Add(TfUi.Text("This Unity scene has no TerraForge sky and weather yet.", TfUi.BodySize, p.text));
                card.Add(TfUi.Space(8));
                var add = TfUi.Button("Add sky and weather to this scene", "Adds the TerraForge sky, fog and weather with TerraForge's starting settings. You can undo this.", () =>
                {
                    var host = CurrentScene() != null ? CurrentScene().gameObject : new GameObject("TerraForge sky and weather");
                    if (host.scene.IsValid() && host.GetComponent<TerraForgeScene>() == null)
                        Undo.RegisterCreatedObjectUndo(host, "Add sky and weather");
                    WeatherBridge.AddTo(host);
                    status = "Added sky and weather. You can undo this.";
                    RebuildPage();
                }, TfButtonStyle.Primary, TfIcon.Sky);
                add.style.alignSelf = Align.FlexStart;
                card.Add(add);
                page.Add(card);
                return page;
            }

            if (ReduceMotion)
                WeatherBridge.SetHoldStill(weather, true);

            var so = new SerializedObject(weather);
            SerializedProperty P(string field) => so.FindProperty("settings." + field);
            float F(string field) { var pr = P(field); return pr != null ? pr.floatValue : 0f; }
            var sections = new List<TfSection>();
            void Changed()
            {
                so.Update();
                WeatherBridge.Refresh(weather);
                foreach (var s in sections) s.Refresh();
            }
            void AddSlider(VisualElement to, string field, string label, string tip, float min, float max)
            {
                var prop = P(field);
                if (prop != null) to.Add(TfUi.Slider(prop, label, tip, min, max));
            }

            // What you need now: presets and the time of day.
            page.Add(TfUi.Heading("Presets"));
            var presets = new VisualElement { style = { flexDirection = FlexDirection.Row, flexWrap = Wrap.Wrap } };
            foreach (string name in WeatherBridge.PresetNames())
            {
                string n = name;
                var b = TfUi.Button(n, $"Sets clouds, fog, rain, snow and wind to \"{n}\". Time of day and wind direction stay. You can undo this.", () =>
                {
                    WeatherBridge.ApplyPreset(weather, n);
                    status = $"Weather preset: {n}. You can undo this.";
                    Changed();
                });
                TfUi.Margin(b, 0, 6, 6, 0);
                presets.Add(b);
            }
            page.Add(presets);
            var now = TfUi.Card();
            AddSlider(now, "time_of_day", "Time of day (hours)", "Hour of the day, 0 to 24. 12 is midday.", 0f, 24f);
            page.Add(now);

            page.Add(TfUi.Space(6));
            var sky = new TfSection("weather", "sky", TfKind.World, "Clouds, fog, rain and snow",
                () => $"Clouds {F("clouds"):0.00}, fog {F("fog"):0.00}, rain {F("rain"):0.00}, snow {F("snow"):0.00}", firstOpen: true);
            AddSlider(sky.Body, "clouds", "Clouds", "How much of the sky is covered: 0 = clear, 1 = fully cloudy.", 0f, 1f);
            AddSlider(sky.Body, "fog", "Fog", "How thick the ground fog is: 0 = none, 1 = very thick.", 0f, 1f);
            AddSlider(sky.Body, "rain", "Rain", "How hard it rains: 0 = none, 1 = a storm.", 0f, 1f);
            AddSlider(sky.Body, "snow", "Snowfall", "How hard it snows: 0 = none, 1 = a blizzard.", 0f, 1f);
            AddSlider(sky.Body, "fog_height", "Fog height (m)", "How far the fog reaches above the fog floor, in metres.", 1f, 300f);
            AddSlider(sky.Body, "fog_floor", "Fog floor (m)", "World height where the fog is thickest, in metres.", -200f, 500f);
            sections.Add(sky);

            var wind = new TfSection("weather", "wind", TfKind.Motion, "Wind",
                () => $"{F("wind_speed"):0.#} m/s from {F("wind_from"):0}°, gusts {F("gusts"):0.00}");
            AddSlider(wind.Body, "wind_speed", "Wind strength (m/s)", "Steady wind speed in metres per second. 5 is a breeze, 15 is strong.", 0f, 30f);
            AddSlider(wind.Body, "wind_from", "Wind comes from (°)", "Compass direction the wind blows from: 0 = north, 90 = east (TerraForge's compass).", 0f, 360f);
            AddSlider(wind.Body, "gusts", "Gusts", "How much the wind rises and falls: 0 = steady, 1 = very gusty.", 0f, 1f);
            sections.Add(wind);

            var follows = P("ground_follows_weather");
            var ground = new TfSection("weather", "ground", TfKind.Look, "Wet ground and snow cover",
                () => follows != null && follows.boolValue ? "Follows the weather" : $"Wetness {F("wetness"):0.00}, snow {F("snow_cover"):0.00}");
            var setByHand = new VisualElement();
            if (follows != null)
                ground.Body.Add(TfUi.Toggle(follows, "Ground follows the weather", "On: rain makes the ground wet and snow covers it. Off: set wetness and snow cover yourself."));
            AddSlider(setByHand, "wetness", "Ground wetness", "How wet surfaces look: darker and shinier. Used when the ground does not follow the weather.", 0f, 1f);
            AddSlider(setByHand, "snow_cover", "Snow on ground", "How much snow lies on the ground. Used when the ground does not follow the weather.", 0f, 1f);
            ground.Body.Add(setByHand);
            void UpdateHand() => setByHand.SetEnabled(follows == null || !follows.boolValue);
            UpdateHand();
            sections.Add(ground);

            var sun = new TfSection("weather", "sun", TfKind.Shape, "The sun's path",
                () => $"Up {F("sunrise"):0.#}h, down {F("sunset"):0.#}h, highest {F("highest_sun"):0}°");
            AddSlider(sun.Body, "sunrise", "Sunrise time (hours)", "Hour the sun comes up.", 0f, 24f);
            AddSlider(sun.Body, "sunset", "Sunset time (hours)", "Hour the sun goes down.", 0f, 24f);
            AddSlider(sun.Body, "highest_sun", "Highest sun (°)", "How high the sun gets at midday, in degrees above the horizon.", 0f, 90f);
            AddSlider(sun.Body, "sunrise_direction", "Sunrise direction (°)", "Compass direction where the sun comes up: 90 = east.", 0f, 360f);
            sections.Add(sun);

            var play = new TfSection("weather", "play", TfKind.Play, "Movement in the Scene view",
                () => ReduceMotion ? "Held still (Reduce motion is on)" : WeatherBridge.HoldStill(weather) ? "Held still" : "Moving");
            var moves = TfUi.Toggle("Weather moves", ReduceMotion
                    ? "Held still because Reduce motion is on (Settings page)."
                    : "On: clouds drift, rain falls and plants sway. Off: everything holds still. In the Scene view, turn on \"Always Refresh\" to see it move.",
                !WeatherBridge.HoldStill(weather), on =>
                {
                    Undo.RecordObject(weather, on ? "Let the weather move" : "Hold the weather still");
                    WeatherBridge.SetHoldStill(weather, !on);
                    play.Refresh();
                });
            moves.SetEnabled(!ReduceMotion);
            play.Body.Add(moves);
            play.Body.Add(TfUi.Hint("Reduce motion on the Settings page holds the weather still everywhere."));
            sections.Add(play);

            foreach (var s in sections) page.Add(s);
            page.TrackSerializedObjectValue(so, _ =>
            {
                Changed();
                UpdateHand();
                status = "Changed the weather. You can undo this.";
            });
            return page;
        }

        // ---------- Painted look ----------

        string LookSignature()
        {
            var looks = TerraForgeFind.All<TerraForgeLook>();
            bool missing = GraphicsSettings.currentRenderPipeline == null || SetupUrp.LookFeatureMissing();
            return looks.Length + "|" + missing + "|" + (looks.Length > 0 ? looks[0].GetHashCode() : 0);
        }

        VisualElement LookPageNative()
        {
            var p = TfUi.Pal;
            var page = new VisualElement();
            if (GraphicsSettings.currentRenderPipeline == null || SetupUrp.LookFeatureMissing())
                page.Add(TfUi.Notice("The URP renderer has no TerraForge Look feature yet, so outlines, hatching and paper won't draw.", TfNotice.Warning,
                    TfUi.Button("Add it", "Sets up URP for TerraForge, which adds the TerraForge Look renderer feature. Edit > Undo takes it back.", RunSetupAndRefresh)));

            var looks = TerraForgeFind.All<TerraForgeLook>();
            if (looks.Length == 0)
            {
                var card = TfUi.Card();
                card.Add(TfUi.Text("This Unity scene has no TerraForge Look yet.", TfUi.BodySize, p.text));
                card.Add(TfUi.Space(8));
                var add = TfUi.Button("Add a look to this scene", "Makes a TerraForge Look object. It starts as Ink on paper. Edit > Undo takes it back.", () =>
                {
                    var go = new GameObject("TerraForge Look");
                    Undo.RegisterCreatedObjectUndo(go, "Add TerraForge look");
                    go.AddComponent<TerraForgeLook>().Apply();
                    status = "Added a TerraForge Look (Ink on paper). You can undo this.";
                    RebuildPage();
                }, TfButtonStyle.Primary, TfIcon.Look);
                add.style.alignSelf = Align.FlexStart;
                card.Add(add);
                page.Add(card);
                return page;
            }
            var look = looks[0];
            if (looks.Length > 1)
                page.Add(TfUi.Notice($"This scene has {looks.Length} TerraForge Looks; only one is used. Remove the others.", TfNotice.Warning));

            // What you need now: the six looks and Before / After.
            page.Add(TfUi.Heading("Pick a look"));
            var nowLabel = TfUi.Hint("");
            page.Add(nowLabel);
            page.Add(TfUi.Space(4));
            var grid = new VisualElement { style = { flexDirection = FlexDirection.Row, flexWrap = Wrap.Wrap } };
            var tiles = new Dictionary<LookPreset, Button>();
            foreach (LookPreset preset in Enum.GetValues(typeof(LookPreset)))
            {
                var pr = preset;
                var b = TfUi.Button(LookPresets.Label(pr), LookPresets.Help(pr) + " You can undo this.", () =>
                {
                    Undo.RecordObject(look, "Look: " + LookPresets.Label(pr));
                    look.UsePreset(pr);
                    EditorUtility.SetDirty(look);
                    status = $"Look set to {LookPresets.Label(pr)}. Edit > Undo takes it back.";
                    SceneView.RepaintAll();
                    RebuildPage();
                });
                b.style.width = new Length(31, LengthUnit.Percent);
                b.style.flexGrow = 1;
                b.style.minWidth = 120f;
                b.style.minHeight = 34f;
                TfUi.Margin(b, 0, 6, 6, 0);
                tiles[pr] = b;
                grid.Add(b);
            }
            page.Add(grid);
            void MarkCurrent()
            {
                string name = CurrentLookName(look);
                nowLabel.text = "Now: " + name;
                foreach (var pair in tiles)
                    TfUi.Border(pair.Value, LookPresets.Label(pair.Key) == name ? p.accent : p.border, LookPresets.Label(pair.Key) == name ? 2f : 1f);
            }
            MarkCurrent();

            var compare = TfUi.Card();
            compare.Add(TfUi.Toggle("Show the scene before the look", "Shows the scene without the look, to compare. Turn it off to see the look again.", look.showBefore, on =>
            {
                Undo.RecordObject(look, on ? "Show before" : "Show after");
                look.showBefore = on;
                look.Apply();
                EditorUtility.SetDirty(look);
                SceneView.RepaintAll();
            }));
            page.Add(compare);

            var so = new SerializedObject(look);
            SerializedProperty P(string field) => so.FindProperty("settings." + field);
            LookSettings S() => look.settings ?? LookPresets.Settings(LookPreset.Natural);
            var sections = new List<TfSection>();
            void AddSlider(VisualElement to, string field, string label, string tip, float min, float max)
            {
                var prop = P(field);
                if (prop != null) to.Add(TfUi.Slider(prop, label, tip, min, max));
            }
            void AddColour(VisualElement to, string label, string tip, Func<float[]> get)
            {
                float[] c = get();
                var field = new ColorField(label) { showAlpha = false, hdr = false, tooltip = tip };
                field.value = c != null && c.Length >= 3 ? new Color(c[0], c[1], c[2]).gamma : Color.white;
                var l = field.Q<Label>(className: "unity-base-field__label");
                if (l != null) { l.style.color = p.text; l.style.minWidth = 170f; }
                field.style.marginBottom = 4f;
                field.RegisterValueChangedCallback(e =>
                {
                    Undo.RecordObject(look, "Change " + label.ToLowerInvariant());
                    Color lin = e.newValue.linear;
                    float[] target = get();
                    if (target == null || target.Length < 3) return;
                    target[0] = lin.r; target[1] = lin.g; target[2] = lin.b;
                    look.Apply();
                    EditorUtility.SetDirty(look);
                    SceneView.RepaintAll();
                    MarkCurrent();
                });
                to.Add(field);
            }

            page.Add(TfUi.Space(6));
            var light = new TfSection("look", "light", TfKind.Look, "Light and colour",
                () => (S().light_steps == 0 ? "Smooth light" : $"{S().light_steps} light bands") + $", colour strength {S().saturation:0.00}", firstOpen: true);
            var enabledProp = P("enabled");
            if (enabledProp != null) light.Body.Add(TfUi.Toggle(enabledProp, "Look is on", "Off draws the scene as it is lit (Natural)."));
            var steps = P("light_steps");
            if (steps != null)
                light.Body.Add(TfUi.SliderInt(steps, "Light bands", "0 = smooth light, 2 to 6 = flat bands like a cartoon.", 0, 6));
            AddSlider(light.Body, "step_softness", "Band edges", "0 = hard edge, 1 = very soft.", 0f, 1f);
            AddSlider(light.Body, "saturation", "Colour strength", "0 = grey, 1 = as is, up to 1.5 = stronger.", 0f, 1.5f);
            AddSlider(light.Body, "tint_amount", "Painted colour", "How strongly the shadow and light colours paint the scene.", 0f, 1f);
            AddColour(light.Body, "Shadow colour", "Painted into the shaded side.", () => S().shadow_tint);
            AddColour(light.Body, "Light colour", "Painted into the lit side.", () => S().light_tint);
            sections.Add(light);

            var lines = new TfSection("look", "lines", TfKind.Shape, "Outlines",
                () => S().outline_width <= 0f || S().outline_amount <= 0f ? "No outlines" : $"{S().outline_width:0.#} px, strength {S().outline_amount:0.00}");
            AddSlider(lines.Body, "outline_width", "Outline width (px)", "Width in pixels of a picture 1080 pixels high, so lines keep their thickness on any screen. 0 = no outlines.", 0f, 6f);
            AddSlider(lines.Body, "outline_amount", "Outline strength", "How dark the outlines are.", 0f, 1f);
            AddSlider(lines.Body, "crease_lines", "Lines on folds", "Also draw lines where a surface folds or creases.", 0f, 1f);
            AddColour(lines.Body, "Ink colour", "The colour of outlines and hatching.", () => S().ink);
            sections.Add(lines);

            var hatch = new TfSection("look", "hatch", TfKind.Shape, "Hatching",
                () => S().hatching <= 0f ? "No hatching" : $"Strength {S().hatching:0.00}, {S().hatch_spacing:0.#} px apart, {S().hatch_angle:0}°");
            AddSlider(hatch.Body, "hatching", "Hatching", "Pen lines in the darker parts.", 0f, 1f);
            AddSlider(hatch.Body, "hatch_spacing", "Gap between lines (px)", "Pixels between hatch lines, in a picture 1080 pixels high.", 2f, 30f);
            AddSlider(hatch.Body, "hatch_width", "Line width", "Hatch line width, as a share of the gap.", 0f, 1f);
            AddSlider(hatch.Body, "hatch_angle", "Angle (°)", "Hatch angle in degrees.", 0f, 180f);
            AddSlider(hatch.Body, "hatch_light", "Starts below brightness", "Brightness (0 to 1) under which hatch lines start.", 0.05f, 1f);
            sections.Add(hatch);

            var paper = new TfSection("look", "paper", TfKind.World, "Paper",
                () => S().paper_tint <= 0f && S().grain <= 0f ? "No paper" : $"Wash {S().paper_tint:0.00}, grain {S().grain:0.00}, sky {S().sky_wash:0.00}");
            AddColour(paper.Body, "Paper colour", "The colour of the paper.", () => S().paper);
            AddSlider(paper.Body, "paper_tint", "Paper wash", "Colour gives way to the paper, keeping light and dark.", 0f, 1f);
            AddSlider(paper.Body, "grain", "Paper grain", "How much the paper's grain shows.", 0f, 1f);
            AddSlider(paper.Body, "grain_size", "Grain size (px)", "Grain size in pixels of a picture 1080 pixels high.", 0.5f, 12f);
            AddSlider(paper.Body, "sky_wash", "Sky as paper", "The sky fades to plain paper.", 0f, 1f);
            sections.Add(paper);

            var files = new TfSection("look", "files", TfKind.Files, "look.json files", () => "Load from TerraForge, or save for TerraForge");
            var fileRow = TfUi.Row();
            TfUi.Add(fileRow,
                TfUi.Button("Load look.json…", "Pick a look.json from TerraForge's File > Export look for Unity. You can undo this.", () =>
                {
                    string path = EditorUtility.OpenFilePanel("Load a TerraForge look", "", "json");
                    if (string.IsNullOrEmpty(path)) return;
                    Undo.RecordObject(look, "Load look.json");
                    look.LoadJson(File.ReadAllText(path));
                    EditorUtility.SetDirty(look);
                    status = $"Loaded {Path.GetFileName(path)}. You can undo this.";
                    SceneView.RepaintAll();
                    RebuildPage();
                }, TfButtonStyle.Normal, TfIcon.Import),
                TfUi.Button("Save as look.json…", "Writes these settings as a look.json that TerraForge's Look panel can load.", () =>
                {
                    string path = EditorUtility.SaveFilePanel("Save a TerraForge look", "", "look", "json");
                    if (string.IsNullOrEmpty(path)) return;
                    File.WriteAllText(path, look.ToJson());
                    status = $"Saved {Path.GetFileName(path)}.";
                }, TfButtonStyle.Normal, TfIcon.Files));
            files.Body.Add(fileRow);
            sections.Add(files);

            var own = new TfSection("look", "own", TfKind.More, "Your own characters and props", () => "Use the TerraForge/Look Lit shader");
            own.Body.Add(TfUi.Text("Outlines, hatching and paper reach everything. For the light bands and colours too, give your own materials the "
                + "TerraForge/Look Lit shader (select the material, then pick the shader at the top of the Inspector). Look Lit takes its light "
                + "from TerraForge's sky and weather, so add those too.", TfUi.BodySize, p.text2));
            if (WeatherBridge.Installed && WeatherBridge.FindInScene() == null)
            {
                var go = TfUi.Button("Go to Sky and weather", "The page that adds TerraForge's sky and weather.", () => GoTo(Page.SkyAndWeather), TfButtonStyle.Quiet, TfIcon.Sky);
                go.style.alignSelf = Align.FlexStart;
                go.style.marginTop = 6f;
                own.Body.Add(go);
            }
            sections.Add(own);

            foreach (var s in sections) page.Add(s);
            page.TrackSerializedObjectValue(so, _ =>
            {
                foreach (var s in sections) s.Refresh();
                MarkCurrent();
                SceneView.RepaintAll();
                status = "Changed the look. You can undo this.";
            });
            return page;
        }

        // ---------- Glossary ----------

        VisualElement GlossaryPage()
        {
            var p = TfUi.Pal;
            var page = new VisualElement();
            var searchRow = new VisualElement { style = { flexDirection = FlexDirection.Row, alignItems = Align.Center } };
            searchRow.Add(new TfIconElement(TfIcon.Search, p.text2, 16f) { style = { marginRight = 8f } });
            var search = new TextField { tooltip = "Type part of a word or its meaning." };
            search.style.flexGrow = 1;
            search.style.minHeight = 26f;
            searchRow.Add(search);
            page.Add(searchRow);
            var count = TfUi.Hint("");
            count.style.marginTop = 4f;
            count.style.marginBottom = 6f;
            page.Add(count);
            var list = new VisualElement();
            page.Add(list);

            void Fill(string text)
            {
                list.Clear();
                int n = 0;
                foreach (var t in TfGlossary.Find(text))
                {
                    n++;
                    var card = TfUi.Card();
                    TfUi.Pad(card, 8, 12);
                    card.style.marginBottom = 6f;
                    var head = new VisualElement { style = { flexDirection = FlexDirection.Row, alignItems = Align.Center } };
                    head.Add(TfUi.Text(t.word, TfUi.BodySize + 1f, p.text, bold: true, wrap: false));
                    if (t.unityOnly)
                    {
                        var tag = TfUi.Text("Unity", 10.5f, p.accentText, bold: true, wrap: false);
                        tag.style.backgroundColor = p.accent;
                        TfUi.Round(tag, 3);
                        TfUi.Pad(tag, 1, 5);
                        tag.style.marginLeft = 8f;
                        tag.tooltip = "A word that matters in Unity only.";
                        head.Add(tag);
                    }
                    card.Add(head);
                    card.Add(TfUi.Text(t.meaning, TfUi.BodySize, p.text2));
                    list.Add(card);
                }
                count.text = n == 0 ? "No word matches. Try fewer letters." : $"{n} words";
            }
            search.RegisterValueChangedCallback(e => Fill(e.newValue));
            Fill("");
            page.schedule.Execute(() => search.Focus()).StartingIn(50);
            return page;
        }

        // ---------- Keyboard shortcuts ----------

        static readonly string[][] Shortcuts =
        {
            new[] { "F1", "Open the Glossary", "TerraForge window" },
            new[] { "Ctrl + /  (Cmd + / on a Mac)", "Show these keyboard shortcuts", "TerraForge window" },
            new[] { "F11", "Focus mode: hide the page list and the step-by-step panel", "TerraForge window" },
            new[] { "Esc", "Stop the brush", "TerraForge window and Scene view" },
            new[] { "Left mouse drag", "Paint, place or spread with the brush that is on", "Scene view, brush on" },
            new[] { "Shift + drag", "Do the opposite: remove objects, thin plants, take paint away", "Scene view, brush on" },
            new[] { "[  and  ]", "Make the model paint brush smaller or bigger", "Scene view, painting a model" },
            new[] { "Ctrl + Z / Ctrl + Y", "Undo or redo anything the window did (Cmd on a Mac)", "Everywhere in Unity" },
            new[] { "W / E / R", "Move, turn or resize the selected object (Unity's own handles)", "Scene view" },
            new[] { "F", "Show the selected object", "Scene view" },
            new[] { "Hold right mouse + W A S D", "Fly around, Q / E for down / up, Shift to go faster", "Scene view" },
        };

        VisualElement KeysPage()
        {
            var p = TfUi.Pal;
            var page = new VisualElement();
            var card = TfUi.Card();
            TfUi.Pad(card, 4, 12);
            foreach (var row in Shortcuts)
            {
                var r = new VisualElement { style = { flexDirection = FlexDirection.Row, alignItems = Align.Center } };
                TfUi.Pad(r, 7, 0);
                r.style.borderBottomColor = p.border;
                r.style.borderBottomWidth = 1f;
                var keys = TfUi.Text(row[0], TfUi.BodySize - 0.5f, p.text, bold: true, wrap: true);
                keys.style.width = 200f;
                keys.style.flexShrink = 0;
                keys.style.backgroundColor = p.panel;
                TfUi.Border(keys, p.border);
                TfUi.Round(keys, 4);
                TfUi.Pad(keys, 2, 6);
                keys.style.marginRight = 12f;
                r.Add(keys);
                var col = new VisualElement { style = { flexGrow = 1, flexShrink = 1 } };
                col.Add(TfUi.Text(row[1], TfUi.BodySize, p.text));
                col.Add(TfUi.Hint(row[2]));
                r.Add(col);
                card.Add(r);
            }
            page.Add(card);
            page.Add(TfUi.Hint("Unity's own keys can be changed in Edit > Shortcuts (Unity > Shortcuts on a Mac)."));
            return page;
        }

        // ---------- Settings ----------

        VisualElement SettingsPage()
        {
            var p = TfUi.Pal;
            var page = new VisualElement();
            page.Add(TfUi.Heading("Colours"));
            var colours = TfUi.Card();
            var themes = ((TfThemeChoice[])Enum.GetValues(typeof(TfThemeChoice))).ToList();
            colours.Add(TfUi.Choice("Theme", "Follow Unity uses Calm dark with Unity's Dark skin and Calm light with its Light skin. Unity's own fields keep Unity's skin.",
                themes.Select(TfTheme.Label).ToList(), themes.IndexOf(TfTheme.Choice), i =>
                {
                    TfTheme.Choice = themes[i];
                    rootVisualElement.schedule.Execute(() =>
                    {
                        BuildFrame();
                        status = "Theme: " + TfTheme.Label(themes[i]) + ".";
                    });
                }));
            colours.Add(TfUi.Hint("The same three themes as TerraForge's Settings: calm dark, calm light and high contrast."));
            page.Add(colours);

            page.Add(TfUi.Heading("Comfort"));
            var comfort = TfUi.Card();
            comfort.Add(TfUi.Toggle("Reduce motion", "Holds clouds, rain, snow and plant sway still in the Scene view.", ReduceMotion, rm =>
            {
                ReduceMotion = rm;
                status = rm ? "Reduce motion is on: weather holds still." : "Reduce motion is off.";
                Component weather = WeatherBridge.FindInScene();
                if (weather != null && rm)
                    WeatherBridge.SetHoldStill(weather, true);
            }));
            comfort.Add(TfUi.Toggle("Show step by step", "Shows each page's step-by-step tutorial above the page. Off folds it away on every page.", ShowSteps, show =>
            {
                ShowSteps = show;
                rootVisualElement.schedule.Execute(BuildFrame);
            }));
            comfort.Add(TfUi.Toggle("Focus mode", "Hides the page list and the step-by-step panel, so only the page shows. Key: F11.", FocusMode, f =>
            {
                if (f != FocusMode) ToggleFocus();
            }));
            page.Add(comfort);
            return page;
        }
    }
}
