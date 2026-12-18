using System;
using System.Collections.Generic;
using System.Linq;
using UnityEditor;
using UnityEditor.UIElements;
using UnityEngine;
using UnityEngine.UIElements;

namespace TerraForge.EditorTools
{
    /// <summary>
    /// The Effects page: make TerraForge's ready-made effects, bring in effects exported from the
    /// app, put them in the scene, and change them with TerraForge's words (how many, how long they
    /// live, speed, size, colour over life, gravity, wind, wobble, the shape they come from, trails
    /// and bouncing). The effects are ordinary Particle Systems, so Unity's own Particle System
    /// editor takes over for anything more.
    /// </summary>
    public partial class TerraForgeWindow
    {
        int effectSystemIndex;

        static GameObject SelectedEffect() => EffectPresets.RootOf(Selection.activeGameObject);

        string EffectsSignature()
        {
            var root = SelectedEffect();
            if (root == null) return "none";
            var systems = root.GetComponentsInChildren<ParticleSystem>(true);
            return string.Join("|", root.GetHashCode(), systems.Length, effectSystemIndex, PrefabUtility.IsPartOfPrefabInstance(root), EditorUtility.IsPersistent(root));
        }

        VisualElement EffectsPageNative()
        {
            var page = new VisualElement();
            var root = SelectedEffect();
            if (root != null && !EditorUtility.IsPersistent(root))
            {
                page.Add(EffectCard(root));
                page.Add(TfUi.Space(6));
            }
            page.Add(EffectPresetsSection(root == null));
            page.Add(EffectImportSection());
            page.Add(EffectLibrarySection());
            if (root == null)
            {
                page.Add(TfUi.Space(6));
                page.Add(TfUi.Notice("Select an effect in the scene to change it here.", TfNotice.Info));
            }
            return page;
        }

        // ---------- making and bringing in ----------

        VisualElement EffectPresetsSection(bool open)
        {
            var presets = EffectPresets.All();
            var section = new TfSection("effects", "presets", TfKind.Start, "Start from a ready-made effect", () => $"{presets.Count} effects", open);
            var body = section.Body;
            body.Add(TfUi.Hint("The same ready-made effects as TerraForge. Each one is copied into Assets/TerraForge/Effects, built as a prefab and put in the scene: on the selected object, or where the Scene view looks."));
            if (presets.Count == 0)
            {
                body.Add(TfUi.Notice("The ready-made effects were not found in this package (its EffectPresets~ folder).", TfNotice.Warning));
                return section;
            }
            var tiles = new VisualElement { style = { flexDirection = FlexDirection.Row, flexWrap = Wrap.Wrap, marginTop = 6f } };
            foreach (var preset in presets)
            {
                var pr = preset;
                var b = TfUi.Button(pr.label, pr.help + " You can undo putting it in the scene.", () =>
                {
                    try
                    {
                        var prefab = EffectPresets.Make(pr);
                        var placed = EffectPresets.Place(prefab);
                        effectSystemIndex = 0;
                        status = $"Made {pr.label} and put it in the scene as {placed.name}. Its prefab is in {AssetDatabase.GetAssetPath(prefab)}.";
                    }
                    catch (Exception e)
                    {
                        status = $"{pr.label} could not be made: {e.Message}";
                    }
                    RebuildPage();
                }, TfButtonStyle.Normal, TfIcon.Sparkle);
                b.style.width = new Length(46, LengthUnit.Percent);
                b.style.flexGrow = 1;
                TfUi.Margin(b, 0, 6, 6, 0);
                tiles.Add(b);
            }
            body.Add(tiles);
            return section;
        }

        VisualElement EffectImportSection()
        {
            var section = new TfSection("effects", "import", TfKind.Files, "Bring in an effect from TerraForge", () => effectFile != null ? effectFile.name : "Pick an .effect.json");
            var body = section.Body;
            body.Add(TfUi.Hint("In TerraForge, use File > Export effect for Unity, then copy the whole exported folder into Assets. Pick its .effect.json here."));
            body.Add(TfUi.Object<TextAsset>("Effect file", "The <name>.effect.json from TerraForge's export.", effectFile, f => { effectFile = f; RebuildPage(); }));
            string path = effectFile != null ? AssetDatabase.GetAssetPath(effectFile) : null;
            bool valid = path != null && path.EndsWith(EffectFile.Extension, StringComparison.OrdinalIgnoreCase);
            if (effectFile != null && !valid)
                body.Add(TfUi.Notice("That file is not a TerraForge effect. Pick the one ending in " + EffectFile.Extension + ".", TfNotice.Warning));
            var row = TfUi.Row(6);
            var build = TfUi.Button("Build the effect", "Makes a prefab of Particle Systems next to the file. Building again replaces it.", () =>
            {
                try
                {
                    var prefab = EffectImportMenu.Build(path);
                    Selection.activeObject = prefab;
                    EditorGUIUtility.PingObject(prefab);
                    status = $"Built {prefab.name}. Put it in the scene below, or drag it in.";
                }
                catch (Exception e)
                {
                    status = "The effect could not be built: " + e.Message;
                }
                RebuildPage();
            }, TfButtonStyle.Primary, TfIcon.Sparkle);
            build.SetEnabled(valid);
            row.Add(build);
            body.Add(TfUi.Space(6));
            body.Add(row);
            return section;
        }

        VisualElement EffectLibrarySection()
        {
            var prefabs = EffectPresets.Prefabs();
            var section = new TfSection("effects", "library", TfKind.Parts, "Effects in this project", () => $"{prefabs.Count} effects");
            var body = section.Body;
            if (prefabs.Count == 0)
            {
                body.Add(TfUi.Hint("None yet. Effects you make or bring in show here."));
                return section;
            }
            foreach (var prefab in prefabs)
            {
                var pf = prefab;
                var row = TfUi.Row(6);
                row.style.alignItems = Align.Center;
                row.style.marginTop = 4f;
                var name = TfUi.Text(pf.name, TfUi.BodySize, TfUi.Pal.text);
                name.style.flexGrow = 1;
                TfUi.Add(row, name,
                    TfUi.Button("Put in the scene", "Adds this effect on the selected object, or where the Scene view looks. You can undo this.", () =>
                    {
                        var placed = EffectPresets.Place(pf);
                        effectSystemIndex = 0;
                        status = $"Put {placed.name} in the scene.";
                        RebuildPage();
                    }, TfButtonStyle.Normal),
                    TfUi.Button("Show", "Shows the prefab in the Project window.", () => EditorGUIUtility.PingObject(pf), TfButtonStyle.Quiet));
                body.Add(row);
            }
            return section;
        }

        // ---------- the selected effect ----------

        VisualElement EffectCard(GameObject root)
        {
            var p = TfUi.Pal;
            var card = new VisualElement();
            var top = TfUi.Card();
            top.Add(TfUi.Text(root.name, TfUi.HeadingSize, p.text, bold: true));
            var systems = root.GetComponentsInChildren<ParticleSystem>(true);
            top.Add(TfUi.Hint($"{systems.Length} parts. Changes show straight away in the Scene view while it plays. You can undo every change."));

            var play = TfUi.Row(6);
            play.style.flexWrap = Wrap.Wrap;
            var first = systems.FirstOrDefault();
            TfUi.Add(play,
                TfUi.Button("Play", "Plays the effect in the Scene view.", () => { Selection.activeGameObject = root; foreach (var s in TopSystems(systems)) s.Play(true); }, TfButtonStyle.Primary, TfIcon.Play),
                TfUi.Button("Start again", "Clears the effect and plays it from the start.", () => { Selection.activeGameObject = root; foreach (var s in TopSystems(systems)) { s.Clear(true); s.Simulate(0f, true, true); s.Play(true); } }, TfButtonStyle.Normal),
                TfUi.Button("Stop", "Stops the effect and clears it.", () => { foreach (var s in TopSystems(systems)) s.Stop(true, ParticleSystemStopBehavior.StopEmittingAndClear); }, TfButtonStyle.Quiet));
            top.Add(TfUi.Space(6));
            top.Add(play);

            var fx = root.GetComponent<TerraForgeEffect>();
            if (fx != null)
            {
                top.Add(TfUi.Space(6));
                top.Add(TfUi.Slider("Water height", "World height of the water surface. Splash parts start when the effect dips below it, and drops hit it.", -50f, 200f, fx.waterHeight, v => { Undo.RecordObject(fx, "Water height"); fx.waterHeight = v; }));
                top.Add(TfUi.Toggle("Hold still", "Reduce motion: shows one still moment instead of moving particles.", fx.holdStill, v => { Undo.RecordObject(fx, "Hold still"); fx.holdStill = v; }));
            }

            var save = TfUi.Row(6);
            save.style.flexWrap = Wrap.Wrap;
            bool instance = PrefabUtility.IsPartOfPrefabInstance(root) && PrefabUtility.GetOutermostPrefabInstanceRoot(root) == root;
            if (instance)
                save.Add(TfUi.Button("Save changes to its prefab", "Saves the changes to the effect's prefab, so every copy of it changes too.", () =>
                {
                    PrefabUtility.ApplyPrefabInstance(root, InteractionMode.UserAction);
                    status = $"Saved the changes to {PrefabUtility.GetCorrespondingObjectFromSource(root)?.name ?? root.name}.";
                }, TfButtonStyle.Normal, TfIcon.Tick));
            save.Add(TfUi.Button("Save as a new effect", "Saves this effect as a new prefab in Assets/TerraForge/Effects.", () =>
            {
                SkeletonMaker.EnsureFolder(EffectPresets.Folder);
                string path = AssetDatabase.GenerateUniqueAssetPath($"{EffectPresets.Folder}/{SkeletonMaker.Safe(root.name)}.prefab");
                var prefab = PrefabUtility.SaveAsPrefabAssetAndConnect(root, path, InteractionMode.UserAction);
                status = prefab != null ? $"Saved {path}." : "The effect could not be saved.";
                RebuildPage();
            }, TfButtonStyle.Quiet, TfIcon.Files));
            top.Add(TfUi.Space(6));
            top.Add(save);
            card.Add(top);

            if (systems.Length == 0) return card;
            effectSystemIndex = Mathf.Clamp(effectSystemIndex, 0, systems.Length - 1);
            var ps = systems[effectSystemIndex];
            card.Add(TfUi.Space(6));
            card.Add(PartsSection(root, systems, ps));
            card.Add(AmountSection(ps));
            card.Add(LifeSection(ps));
            card.Add(ColourSection(ps));
            card.Add(MotionSection(ps));
            card.Add(ShapeSection(ps));
            card.Add(ExtrasSection(ps));
            return card;
        }

        static IEnumerable<ParticleSystem> TopSystems(ParticleSystem[] systems) =>
            systems.Where(s => s.transform.parent == null || s.transform.parent.GetComponentInParent<ParticleSystem>() == null || !systems.Contains(s.transform.parent.GetComponentInParent<ParticleSystem>()));

        VisualElement PartsSection(GameObject root, ParticleSystem[] systems, ParticleSystem ps)
        {
            var section = new TfSection("effects", "parts", TfKind.Parts, "Parts", () => $"Changing: {ps.name}", true);
            var body = section.Body;
            body.Add(TfUi.Hint("An effect is made of parts, like the sparks and the smoke of a fire. Pick the part to change."));
            body.Add(TfUi.Choice("Part", "The part the settings below change.", systems.Select(s => s.name).ToList(), effectSystemIndex, i => { effectSystemIndex = i; RebuildPage(); }));
            body.Add(TfUi.Toggle("Turned on", "Turn a part off to see the effect without it.", ps.gameObject.activeSelf, v => { Undo.RecordObject(ps.gameObject, "Turn part on or off"); ps.gameObject.SetActive(v); }));
            var row = TfUi.Row(6);
            row.style.flexWrap = Wrap.Wrap;
            TfUi.Add(row,
                TfUi.Button("Copy this part", "Adds a copy of this part next to it. You can undo this.", () =>
                {
                    var copy = UnityEngine.Object.Instantiate(ps.gameObject, ps.transform.parent);
                    copy.name = ps.name + " copy";
                    Undo.RegisterCreatedObjectUndo(copy, "Copy part");
                    effectSystemIndex = Array.IndexOf(root.GetComponentsInChildren<ParticleSystem>(true), copy.GetComponent<ParticleSystem>());
                    status = $"Copied {ps.name}.";
                    RebuildPage();
                }, TfButtonStyle.Normal),
                TfUi.Button("Remove this part", "Takes this part out of the effect. You can undo this.", () =>
                {
                    if (ps.gameObject == root) { status = "The first part holds the whole effect, so it stays. Turn it off instead."; return; }
                    string n = ps.name;
                    Undo.DestroyObjectImmediate(ps.gameObject);
                    effectSystemIndex = 0;
                    status = $"Removed {n}.";
                    RebuildPage();
                }, TfButtonStyle.Quiet, TfIcon.Cross),
                TfUi.Button("Open in Unity's particle editor", "Selects this part, so the Inspector shows every Particle System setting.", () =>
                {
                    Selection.activeGameObject = ps.gameObject;
                    EditorApplication.ExecuteMenuItem("Window/General/Inspector");
                }, TfButtonStyle.Quiet, TfIcon.Arrow));
            body.Add(TfUi.Space(6));
            body.Add(row);
            return section;
        }

        // ---------- settings ----------

        static void Change(ParticleSystem ps, string what, Action set)
        {
            Undo.RecordObject(ps, what);
            set();
            EditorUtility.SetDirty(ps);
            SceneView.RepaintAll();
        }

        /// <summary>Two sliders for a value picked at random between least and most, or a note when it is a curve.</summary>
        static VisualElement Range(ParticleSystem ps, string label, string tip, float max, Func<ParticleSystem.MinMaxCurve> get, Action<ParticleSystem.MinMaxCurve> set, float scale = 1f)
        {
            var box = new VisualElement();
            var curve = get();
            if (curve.mode != ParticleSystemCurveMode.Constant && curve.mode != ParticleSystemCurveMode.TwoConstants)
            {
                box.Add(TfUi.Text(label, TfUi.BodySize, TfUi.Pal.text));
                box.Add(TfUi.Hint("This changes along a curve. Change it in Unity's particle editor."));
                return box;
            }
            float least = (curve.mode == ParticleSystemCurveMode.Constant ? curve.constant : curve.constantMin) * scale;
            float most = (curve.mode == ParticleSystemCurveMode.Constant ? curve.constant : curve.constantMax) * scale;
            Slider leastSlider = null, mostSlider = null;
            void Write()
            {
                float a = leastSlider.value / scale, b = mostSlider.value / scale;
                var c = Mathf.Approximately(a, b) ? new ParticleSystem.MinMaxCurve(a) : new ParticleSystem.MinMaxCurve(Mathf.Min(a, b), Mathf.Max(a, b));
                Change(ps, label, () => set(c));
            }
            leastSlider = TfUi.Slider(label + ", least", tip + " Each particle gets a random value between least and most.", 0f, Mathf.Max(max, least), least, _ => Write());
            mostSlider = TfUi.Slider(label + ", most", tip + " Set least and most the same for no randomness.", 0f, Mathf.Max(max, most), most, _ => Write());
            box.Add(leastSlider);
            box.Add(mostSlider);
            return box;
        }

        VisualElement AmountSection(ParticleSystem ps)
        {
            var emission = ps.emission;
            var main = ps.main;
            var section = new TfSection("effects", "amount", TfKind.Amount, "How many", () => $"{emission.rateOverTime.constantMax:0.#} a second, {emission.burstCount} bursts", true);
            var body = section.Body;
            body.Add(Range(ps, "Per second", "How many particles come out each second.", 500f, () => ps.emission.rateOverTime, c => { var e = ps.emission; e.rateOverTime = c; }));
            if (emission.burstCount > 0)
            {
                var burst = emission.GetBurst(0);
                body.Add(TfUi.SliderInt("Burst", "How many particles come out at once in the first burst.", 0, Mathf.Max(500, (int)burst.count.constantMax), (int)burst.count.constantMax, v =>
                    Change(ps, "Burst", () => { var e = ps.emission; var b = e.GetBurst(0); b.count = new ParticleSystem.MinMaxCurve(v); e.SetBurst(0, b); })));
            }
            else
            {
                var add = TfUi.Button("Add a burst", "Adds one burst of particles at the start.", () =>
                {
                    Change(ps, "Add burst", () => { var e = ps.emission; e.SetBursts(new[] { new ParticleSystem.Burst(0f, 20) }); });
                    RebuildPage();
                }, TfButtonStyle.Quiet);
                add.style.alignSelf = Align.FlexStart;
                body.Add(add);
            }
            body.Add(TfUi.SliderInt("Most at once", "The most particles this part shows at one time.", 1, Mathf.Max(10000, main.maxParticles), main.maxParticles, v => Change(ps, "Most at once", () => { var m = ps.main; m.maxParticles = v; })));
            body.Add(TfUi.Toggle("Keeps going", "On: it keeps making particles. Off: it plays once.", main.loop, v => Change(ps, "Keeps going", () => { var m = ps.main; m.loop = v; })));
            body.Add(TfUi.Slider("Plays for (seconds)", "How long one round of the effect lasts.", 0.05f, 30f, main.duration, v =>
            {
                bool playing = ps.isPlaying;
                Change(ps, "Plays for", () =>
                {
                    ps.Stop(true, ParticleSystemStopBehavior.StopEmittingAndClear);
                    var m = ps.main; m.duration = v;
                    if (playing) ps.Play(true);
                });
            }));
            return section;
        }

        VisualElement LifeSection(ParticleSystem ps)
        {
            var section = new TfSection("effects", "life", TfKind.Shape, "Life, speed and size", () => $"Lives {ps.main.startLifetime.constantMax:0.##} s");
            var body = section.Body;
            body.Add(Range(ps, "Lives for (seconds)", "How long each particle lasts.", 20f, () => ps.main.startLifetime, c => { var m = ps.main; m.startLifetime = c; }));
            body.Add(Range(ps, "Speed (m/s)", "How fast each particle leaves.", 50f, () => ps.main.startSpeed, c => { var m = ps.main; m.startSpeed = c; }));
            body.Add(Range(ps, "Size (m)", "How big each particle starts.", 10f, () => ps.main.startSize, c => { var m = ps.main; m.startSize = c; }));
            body.Add(Range(ps, "Starting turn (degrees)", "How far each particle is turned when it appears.", 360f, () => ps.main.startRotation, c => { var m = ps.main; m.startRotation = c; }, Mathf.Rad2Deg));

            var sol = ps.sizeOverLifetime;
            body.Add(TfUi.Toggle("Size changes over life", "Grows or shrinks each particle along the curve below, from birth (left) to end (right).", sol.enabled, v =>
            {
                Change(ps, "Size over life", () => { var s = ps.sizeOverLifetime; s.enabled = v; if (v && s.size.mode != ParticleSystemCurveMode.Curve) s.size = new ParticleSystem.MinMaxCurve(1f, AnimationCurve.EaseInOut(0f, 1f, 1f, 0f)); });
                RebuildPage();
            }));
            if (sol.enabled && sol.size.mode == ParticleSystemCurveMode.Curve)
            {
                var field = new CurveField("Size over life") { value = sol.size.curve, tooltip = "1 is the starting size, 0 is gone." };
                field.RegisterValueChangedCallback(e => Change(ps, "Size over life", () => { var s = ps.sizeOverLifetime; s.size = new ParticleSystem.MinMaxCurve(s.size.curveMultiplier, e.newValue); }));
                body.Add(field);
            }
            return section;
        }

        VisualElement ColourSection(ParticleSystem ps)
        {
            var main = ps.main;
            var section = new TfSection("effects", "colour", TfKind.Look, "Colour", () => "Colour and fading");
            var body = section.Body;
            var start = main.startColor;
            if (start.mode == ParticleSystemGradientMode.Color || start.mode == ParticleSystemGradientMode.TwoColors)
            {
                bool two = start.mode == ParticleSystemGradientMode.TwoColors;
                var a = new ColorField(two ? "Starting colour, one end" : "Starting colour") { value = two ? start.colorMin : start.color, showAlpha = true, hdr = true, tooltip = "The colour each particle starts with." };
                var b = new ColorField("Starting colour, other end") { value = two ? start.colorMax : start.color, showAlpha = true, hdr = true, tooltip = "Each particle gets a random colour between the two ends. Set them the same for one colour." };
                void Write() => Change(ps, "Starting colour", () => { var m = ps.main; m.startColor = a.value == b.value ? new ParticleSystem.MinMaxGradient(a.value) : new ParticleSystem.MinMaxGradient(a.value, b.value); });
                a.RegisterValueChangedCallback(_ => Write());
                b.RegisterValueChangedCallback(_ => Write());
                body.Add(a);
                body.Add(b);
            }
            else body.Add(TfUi.Hint("The starting colour comes from a gradient. Change it in Unity's particle editor."));

            var col = ps.colorOverLifetime;
            body.Add(TfUi.Toggle("Colour changes over life", "Tints each particle along the bar below, from birth (left) to end (right). See-through at the right end fades it out.", col.enabled, v =>
            {
                Change(ps, "Colour over life", () =>
                {
                    var c = ps.colorOverLifetime;
                    c.enabled = v;
                    if (v && c.color.mode != ParticleSystemGradientMode.Gradient)
                    {
                        var g = new Gradient();
                        g.SetKeys(new[] { new GradientColorKey(Color.white, 0f), new GradientColorKey(Color.white, 1f) }, new[] { new GradientAlphaKey(1f, 0f), new GradientAlphaKey(1f, 0.7f), new GradientAlphaKey(0f, 1f) });
                        c.color = new ParticleSystem.MinMaxGradient(g);
                    }
                });
                RebuildPage();
            }));
            if (col.enabled && col.color.mode == ParticleSystemGradientMode.Gradient)
            {
                var field = new GradientField("Colour over life") { value = col.color.gradient, tooltip = "Click to change the colours and how see-through they are along each particle's life." };
                field.RegisterValueChangedCallback(e => Change(ps, "Colour over life", () => { var c = ps.colorOverLifetime; c.color = new ParticleSystem.MinMaxGradient(e.newValue); }));
                body.Add(field);
            }
            var renderer = ps.GetComponent<ParticleSystemRenderer>();
            if (renderer != null)
            {
                var mat = new ObjectField("Look (material)") { objectType = typeof(Material), allowSceneObjects = false, value = renderer.sharedMaterial, tooltip = "The material the particles are drawn with. Make one on the Materials page." };
                mat.RegisterValueChangedCallback(e => { Undo.RecordObject(renderer, "Particle look"); renderer.sharedMaterial = e.newValue as Material; });
                body.Add(mat);
            }
            return section;
        }

        VisualElement MotionSection(ParticleSystem ps)
        {
            var section = new TfSection("effects", "motion", TfKind.Motion, "Forces", () => $"Gravity {ps.main.gravityModifier.constant:0.##}");
            var body = section.Body;
            var main = ps.main;
            body.Add(TfUi.Slider("Gravity", "How strongly particles fall. 1 is normal falling, below 0 makes them rise.", -2f, 3f, main.gravityModifier.constant, v => Change(ps, "Gravity", () => { var m = ps.main; m.gravityModifier = v; })));
            var ext = ps.externalForces;
            body.Add(TfUi.Slider("Wind", "How much Wind Zones (and TerraForge's wind) push the particles. 0 is none.", 0f, 3f, ext.enabled ? ext.multiplier : 0f, v =>
                Change(ps, "Wind", () => { var x = ps.externalForces; x.enabled = v > 0f; x.multiplier = v; })));
            var limit = ps.limitVelocityOverLifetime;
            body.Add(TfUi.Slider("Air drag", "How quickly particles slow down. 0 is no slowing.", 0f, 5f, limit.enabled ? limit.drag.constant : 0f, v =>
                Change(ps, "Air drag", () => { var l = ps.limitVelocityOverLifetime; l.enabled = v > 0f; l.drag = v; l.limit = new ParticleSystem.MinMaxCurve(10000f); })));
            var noise = ps.noise;
            body.Add(TfUi.Slider("Wobble", "Random wandering, like smoke or fireflies. 0 is none.", 0f, 5f, noise.enabled ? noise.strength.constant : 0f, v =>
                Change(ps, "Wobble", () => { var n = ps.noise; n.enabled = v > 0f; n.strength = v; })));
            if (noise.enabled)
                body.Add(TfUi.Slider("Wobble size", "Small values make long, slow swirls; big values make quick jitter.", 0.05f, 5f, noise.frequency, v => Change(ps, "Wobble size", () => { var n = ps.noise; n.frequency = v; })));
            var vel = ps.velocityOverLifetime;
            body.Add(TfUi.Slider("Swirl", "Spins particles around the part's up axis, in turns per second.", -3f, 3f, vel.enabled ? vel.orbitalY.constant / (2f * Mathf.PI) : 0f, v =>
                Change(ps, "Swirl", () => { var o = ps.velocityOverLifetime; o.enabled = !Mathf.Approximately(v, 0f) || o.x.constant != 0f || o.y.constant != 0f || o.z.constant != 0f; o.orbitalY = v * 2f * Mathf.PI; })));
            return section;
        }

        static readonly ParticleSystemShapeType[] ShapeTypes =
        {
            ParticleSystemShapeType.Sphere, ParticleSystemShapeType.Hemisphere, ParticleSystemShapeType.Cone,
            ParticleSystemShapeType.Box, ParticleSystemShapeType.Circle, ParticleSystemShapeType.SingleSidedEdge,
        };

        static readonly string[] ShapeLabels = { "Ball (all ways)", "Half ball (upward)", "Cone (a spray)", "Box", "Flat ring", "Line" };

        VisualElement ShapeSection(ParticleSystem ps)
        {
            var shape = ps.shape;
            int index = Array.IndexOf(ShapeTypes, shape.shapeType);
            var section = new TfSection("effects", "shape", TfKind.World, "Where they come from", () => index >= 0 ? ShapeLabels[index] : shape.shapeType.ToString());
            var body = section.Body;
            if (index < 0)
            {
                body.Add(TfUi.Hint($"This part comes from a {shape.shapeType} shape. Change it in Unity's particle editor."));
                return section;
            }
            body.Add(TfUi.Choice("Shape", "The shape particles come out of, and which way they head.", ShapeLabels.ToList(), index, i =>
            {
                Change(ps, "Shape", () => { var s = ps.shape; s.enabled = true; s.shapeType = ShapeTypes[i]; });
                RebuildPage();
            }));
            if (shape.shapeType == ParticleSystemShapeType.Box)
                body.Add(TfUi.Slider("Box size (m)", "How big the box is on each side.", 0.01f, 50f, shape.scale.x, v => Change(ps, "Box size", () => { var s = ps.shape; s.scale = new Vector3(v, v, v); })));
            else
                body.Add(TfUi.Slider("Size (m)", "How far from the middle particles can appear.", 0f, 50f, shape.radius, v => Change(ps, "Shape size", () => { var s = ps.shape; s.radius = Mathf.Max(0.0001f, v); })));
            if (shape.shapeType == ParticleSystemShapeType.Cone)
                body.Add(TfUi.Slider("Spread (degrees)", "How wide the spray opens. 0 is a straight line.", 0f, 90f, shape.angle, v => Change(ps, "Spread", () => { var s = ps.shape; s.angle = v; })));
            if (shape.shapeType != ParticleSystemShapeType.Box && shape.shapeType != ParticleSystemShapeType.SingleSidedEdge)
                body.Add(TfUi.Slider("From the inside too", "0: only from the surface. 1: from anywhere inside.", 0f, 1f, shape.radiusThickness, v => Change(ps, "Thickness", () => { var s = ps.shape; s.radiusThickness = v; })));
            return section;
        }

        VisualElement ExtrasSection(ParticleSystem ps)
        {
            var section = new TfSection("effects", "extras", TfKind.More, "Trails and bouncing", () => (ps.trails.enabled ? "Trails" : "No trails") + ", " + (ps.collision.enabled ? "bounces" : "no bouncing"));
            var body = section.Body;
            var trails = ps.trails;
            body.Add(TfUi.Toggle("Leaves a trail", "Each particle draws a ribbon behind it.", trails.enabled, v =>
            {
                Change(ps, "Trails", () =>
                {
                    var t = ps.trails; t.enabled = v;
                    var r = ps.GetComponent<ParticleSystemRenderer>();
                    if (v && r != null && r.trailMaterial == null) r.trailMaterial = r.sharedMaterial;
                });
                RebuildPage();
            }));
            if (trails.enabled)
            {
                body.Add(TfUi.Slider("Trail length", "How long the trail lasts, as a share of the particle's life.", 0f, 1f, trails.lifetime.constant, v => Change(ps, "Trail length", () => { var t = ps.trails; t.lifetime = v; })));
                body.Add(TfUi.Slider("Trail width", "How wide the trail is, as a share of the particle's size.", 0f, 2f, trails.widthOverTrail.constant, v => Change(ps, "Trail width", () => { var t = ps.trails; t.widthOverTrail = v; })));
            }
            var collision = ps.collision;
            body.Add(TfUi.Toggle("Bounces off things", "Particles hit the ground and objects with colliders.", collision.enabled, v =>
            {
                Change(ps, "Bouncing", () => { var c = ps.collision; c.enabled = v; if (v) { c.type = ParticleSystemCollisionType.World; c.mode = ParticleSystemCollisionMode.Collision3D; } });
                RebuildPage();
            }));
            if (collision.enabled)
            {
                body.Add(TfUi.Slider("Bounciness", "0: stops dead. 1: bounces back as fast as it hit.", 0f, 1f, collision.bounce.constant, v => Change(ps, "Bounciness", () => { var c = ps.collision; c.bounce = v; })));
                body.Add(TfUi.Toggle("Ends when it hits", "Particles disappear when they hit something.", collision.lifetimeLoss.constant >= 1f, v => Change(ps, "Ends when it hits", () => { var c = ps.collision; c.lifetimeLoss = v ? 1f : 0f; })));
            }
            body.Add(TfUi.Hint("Trails, bouncing and the other Particle System modules all have more settings in Unity's particle editor."));
            return section;
        }
    }
}
