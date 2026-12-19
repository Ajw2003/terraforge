using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using TerraForge.Weather;
using UnityEditor;
using UnityEngine;
using UnityEngine.Playables;
using UnityEngine.Timeline;

namespace TerraForge.EditorTools
{
    /// <summary>What a timeline import will make, worked out before anything changes (shown as the preview).</summary>
    public class TimelinePlan
    {
        public string folder;
        public TimelineFile file;
        public TerraForgeScene scene;
        public TerraForgeWeather weather;
        public readonly List<string> willMake = new List<string>();
        /// <summary>Parts that will be left out; the rest still imports.</summary>
        public readonly List<string> skipped = new List<string>();
        public readonly List<string> problems = new List<string>();
        public GameObject replaces;
        public bool CanImport => file != null && problems.Count == 0;
    }

    /// <summary>
    /// Rebuilds a TerraForge timeline (timeline.json) as a Unity Timeline: a camera track and a shot
    /// (activation) track per camera, an animation track per moving object or character, a clip track
    /// per character, and a Weather track. docs/TIMELINE.md has the format and the axis rules.
    /// </summary>
    public static class TimelineImporter
    {
        public const string FileName = "timeline.json";
        const string RootPrefix = "TerraForge timeline: ";

        public static TimelinePlan Plan(string folder)
        {
            var plan = new TimelinePlan { folder = SceneImporter.StoredPath(folder) };
            string full = SceneImporter.FullPath(folder);
            string path = Path.Combine(full, FileName);
            if (!File.Exists(path))
            {
                plan.problems.Add($"This folder has no {FileName}. Pick the folder TerraForge's Export timeline for Unity made (timeline_<shot>).");
                return plan;
            }
            try
            {
                plan.file = TimelineFile.Parse(File.ReadAllText(path));
            }
            catch (Exception e)
            {
                plan.problems.Add(e.Message);
                return plan;
            }
            TimelineFile f = plan.file;
            if (f.length <= 0f)
                plan.problems.Add("The timeline is 0 seconds long.");

            plan.scene = TerraForgeFind.All<TerraForgeScene>().FirstOrDefault();
            plan.weather = TerraForgeFind.All<TerraForgeWeather>().FirstOrDefault();

            plan.willMake.Add($"Timeline \"{f.name}\": {f.length:0.##} seconds at {f.fps:0.##} frames a second");
            if (f.cameras.Count > 0)
                plan.willMake.Add($"Cameras: {f.cameras.Count}, cutting between them {f.shots.Count} times as in TerraForge's shots");
            foreach (var o in f.objects)
            {
                string label = string.IsNullOrEmpty(o.name) ? o.target.name : o.name;
                if (o.target.IsCharacter)
                    plan.willMake.Add($"Moves the character \"{o.target.name}\"");
                else if (plan.scene != null && FindObject(plan.scene, o.target.id) != null)
                    plan.willMake.Add($"Moves the object \"{o.target.name}\" (TerraForge id {o.target.id})");
                else
                    plan.skipped.Add($"\"{label}\" moves object {o.target.id}, which is not in this Unity scene. Import the TerraForge scene first.");
            }
            foreach (var c in f.characters)
            {
                string glb = string.IsNullOrEmpty(c.file) ? null : SceneBundle.Resolve(full, c.file);
                if (glb == null || !File.Exists(glb))
                    plan.skipped.Add($"Character \"{c.target.name}\": its file {c.file} is missing, so a stand-in shape is used and its {c.clips.Count} animation strips are left out.");
                else
                    plan.willMake.Add($"Character \"{c.target.name}\" with {c.clips.Count} animation strips");
            }
            if (f.settings != null)
            {
                if (plan.weather != null)
                    plan.willMake.Add("Weather track: time of day, clouds, fog, rain, snow and wind change as in TerraForge");
                else
                    plan.skipped.Add("Weather track: this Unity scene has no TerraForge sky and weather. Add it on the Sky and weather tab first.");
            }
            if (f.audio.Count > 0)
            {
                var placed = TerraForgeFind.All<TerraForgeSound>();
                foreach (var a in f.audio)
                {
                    string label = string.IsNullOrEmpty(a.name) ? $"Sound {a.track}" : a.name;
                    int missing = a.clips.Count(c => !File.Exists(SceneImporter.FullPath(SceneBundle.Resolve(full, c.file) ?? "")));
                    plan.willMake.Add($"Sound track \"{label}\" with {a.clips.Count - missing} sounds");
                    if (missing > 0)
                        plan.skipped.Add($"Sound track \"{label}\": {missing} of its sound files are missing from the sounds folder, so those strips are left out.");
                    foreach (long id in a.clips.Where(c => c.from.HasValue).Select(c => c.from.Value).Distinct())
                        if (!placed.Any(p => p.id == id))
                            plan.skipped.Add($"Sound track \"{label}\" plays from placed sound {id}, which is not in this Unity scene, so it is heard everywhere instead. Import the scene's sound first.");
                }
            }
            plan.replaces = TerraForgeFind.All<PlayableDirector>()
                .Select(d => d.gameObject)
                .FirstOrDefault(g => g.name == RootPrefix + f.name);
            return plan;
        }

        static TerraForgeObject FindObject(TerraForgeScene scene, long id) =>
            scene.GetComponentsInChildren<TerraForgeObject>(true).FirstOrDefault(o => o.id == id);

        public static PlayableDirector Import(TimelinePlan plan)
        {
            if (!plan.CanImport)
                throw new InvalidOperationException("This timeline has problems; fix them before importing.");
            TimelineFile f = plan.file;
            string full = SceneImporter.FullPath(plan.folder);
            string folder = SceneImporter.EnsureFolder(SceneImporter.GeneratedRoot + "/Timelines/" + SceneImporter.SafeName(f.name));

            Undo.IncrementCurrentGroup();
            int group = Undo.GetCurrentGroup();
            if (plan.replaces != null)
                Undo.DestroyObjectImmediate(plan.replaces);

            var timeline = ScriptableObject.CreateInstance<TimelineAsset>();
            timeline.name = f.name;
            AssetDatabase.CreateAsset(timeline, AssetDatabase.GenerateUniqueAssetPath($"{folder}/{SceneImporter.SafeName(f.name)}.playable"));
            timeline.editorSettings.frameRate = f.fps > 0 ? f.fps : 30;
            timeline.durationMode = TimelineAsset.DurationMode.FixedLength;
            timeline.fixedDuration = f.length;

            var rootGo = new GameObject(RootPrefix + f.name);
            Undo.RegisterCreatedObjectUndo(rootGo, "Import TerraForge timeline");
            var director = rootGo.AddComponent<PlayableDirector>();
            director.playableAsset = timeline;
            director.extrapolationMode = DirectorWrapMode.Hold;
            director.playOnAwake = true;

            var ctx = new Context { plan = plan, file = f, timeline = timeline, director = director, root = rootGo.transform, full = full, folder = folder };
            var cameras = MakeCameras(ctx);
            MakeShots(ctx, cameras);
            var characters = MakeCharacters(ctx);
            MakeObjectTracks(ctx, characters);
            MakeWeather(ctx);
            MakeAudio(ctx);

            AssetDatabase.SaveAssets();
            Undo.CollapseUndoOperations(group);
            Undo.SetCurrentGroupName("Import TerraForge timeline " + f.name);
            Selection.activeGameObject = rootGo;
            return director;
        }

        class Context
        {
            public TimelinePlan plan;
            public TimelineFile file;
            public TimelineAsset timeline;
            public PlayableDirector director;
            public Transform root;
            public string full, folder;
        }

        // ---------- cameras and shots ----------

        static Dictionary<long, GameObject> MakeCameras(Context ctx)
        {
            var made = new Dictionary<long, GameObject>();
            foreach (var c in ctx.file.cameras)
            {
                string name = string.IsNullOrEmpty(c.name) ? $"Camera {c.id}" : c.name;
                var go = new GameObject(name);
                go.transform.SetParent(ctx.root, false);
                var cam = go.AddComponent<Camera>();
                cam.depth = 10; // over the scene's own camera while its shot plays
                cam.nearClipPlane = 0.1f;
                cam.farClipPlane = 5000f;
                var animator = go.AddComponent<Animator>();
                // Only the shot track turns a camera on.
                go.SetActive(false);

                var clip = NewClip(ctx, name);
                // Position: Unity x = -TerraForge x.
                SetCurve(clip, typeof(Transform), "m_LocalPosition.x", ctx, Get(c.curves, "position.x"), v => -v, -1f);
                SetCurve(clip, typeof(Transform), "m_LocalPosition.y", ctx, Get(c.curves, "position.y"), v => v, 1f);
                SetCurve(clip, typeof(Transform), "m_LocalPosition.z", ctx, Get(c.curves, "position.z"), v => v, 1f);
                // Rotation: x = -tilt, y = 180 - turn, z = 0 (docs/TIMELINE.md: turn 0, tilt 0 looks along -Z).
                SetCurve(clip, typeof(Transform), "localEulerAnglesRaw.x", ctx, Get(c.curves, "tilt"), v => -v, -1f);
                SetCurve(clip, typeof(Transform), "localEulerAnglesRaw.y", ctx, Get(c.curves, "turn"), v => 180f - v, -1f);
                SetConstant(clip, typeof(Transform), "localEulerAnglesRaw.z", ctx, 0f);
                // Vertical field of view in degrees in both.
                SetCurve(clip, typeof(Camera), "field of view", ctx, Get(c.curves, "fov"), v => v, 1f);

                var track = ctx.timeline.CreateTrack<AnimationTrack>(null, name);
                track.trackOffset = TrackOffset.ApplyTransformOffsets;
                AddWholeClip(ctx, track, clip, name);
                ctx.director.SetGenericBinding(track, animator);
                made[c.id] = go;
            }
            return made;
        }

        static void MakeShots(Context ctx, Dictionary<long, GameObject> cameras)
        {
            foreach (var group in ctx.file.shots.GroupBy(s => s.camera))
            {
                if (!cameras.TryGetValue(group.Key, out GameObject cam))
                {
                    TerraForgeNotices.Add($"Timeline \"{ctx.file.name}\": a shot uses camera {group.Key}, which the file does not list. That shot is left out.");
                    continue;
                }
                var track = ctx.timeline.CreateTrack<ActivationTrack>(null, "Shots: " + cam.name);
                track.postPlaybackState = ActivationTrack.PostPlaybackState.Revert;
                foreach (var s in group.OrderBy(s => s.start))
                {
                    TimelineClip tc = track.CreateDefaultClip();
                    tc.start = s.start;
                    tc.duration = Math.Max(1.0 / Math.Max(1f, ctx.file.fps), s.end - s.start);
                    tc.displayName = cam.name;
                }
                ctx.director.SetGenericBinding(track, cam);
            }
        }

        // ---------- characters ----------

        /// <summary>One holder per character: the outer object follows the move track, the model inside plays the clips.</summary>
        static Dictionary<long, GameObject> MakeCharacters(Context ctx)
        {
            var holders = new Dictionary<long, GameObject>();
            foreach (var c in ctx.file.characters)
            {
                string name = string.IsNullOrEmpty(c.target.name) ? (string.IsNullOrEmpty(c.name) ? "Character" : c.name) : c.target.name;
                GameObject holder = holders.TryGetValue(c.target.id, out GameObject h) ? h : NewHolder(ctx, name);
                holders[c.target.id] = holder;

                GameObject prefab = CharacterPrefab(ctx, c.file);
                GameObject model;
                if (prefab != null)
                    model = (GameObject)PrefabUtility.InstantiatePrefab(prefab);
                else
                {
                    model = GameObject.CreatePrimitive(PrimitiveType.Capsule);
                    model.transform.localPosition = new Vector3(0f, 1f, 0f);
                }
                model.name = name + " model";
                model.transform.SetParent(holder.transform, false);
                if (prefab != null)
                    MaterialImporter.ApplyToCharacter(model, Path.Combine(ctx.full, "materials"));
                if (prefab == null || c.clips.Count == 0)
                    continue;

                // Unity's missing component is not a C# null, so no ?? here.
                var animator = model.GetComponent<Animator>();
                if (animator == null) animator = model.AddComponent<Animator>();
                animator.applyRootMotion = false;
                var clips = ClipsIn(prefab);
                var track = ctx.timeline.CreateTrack<AnimationTrack>(null, string.IsNullOrEmpty(c.name) ? name + " clips" : c.name);
                track.trackOffset = TrackOffset.ApplySceneOffsets;
                var made = new List<(TimelineFile.Strip strip, TimelineClip clip)>();
                foreach (var s in c.clips.OrderBy(s => s.start))
                {
                    if (!clips.TryGetValue(s.clip, out AnimationClip anim))
                    {
                        TerraForgeNotices.Add($"Character \"{name}\": its model has no animation named \"{s.clip}\", so that strip is left out.");
                        continue;
                    }
                    if (anim.legacy)
                        TerraForgeNotices.Add($"Character \"{name}\": the animation \"{s.clip}\" was imported as Legacy, which Timeline can't play. In the .glb's import settings set Animation to Mecanim, then import the timeline again.");
                    TimelineClip tc = track.CreateClip(anim);
                    tc.displayName = s.clip;
                    tc.start = s.start;
                    tc.duration = Math.Max(0.01, s.duration);
                    tc.clipIn = s.clipIn;
                    tc.timeScale = s.speed > 0f ? s.speed : 1.0;
                    if (tc.asset is AnimationPlayableAsset ap)
                        ap.loop = s.loop ? AnimationPlayableAsset.LoopMode.On : AnimationPlayableAsset.LoopMode.Off;
                    made.Add((s, tc));
                }
                // Overlapping strips cross-fade, as in TerraForge; ends that touch nothing ease in and out.
                for (int i = 0; i < made.Count; i++)
                {
                    double blendIn = i > 0 ? Math.Max(0, made[i - 1].strip.End - made[i].strip.start) : 0;
                    double blendOut = i + 1 < made.Count ? Math.Max(0, made[i].strip.End - made[i + 1].strip.start) : 0;
                    made[i].clip.blendInDuration = blendIn;
                    made[i].clip.blendOutDuration = blendOut;
                    if (blendIn <= 0) made[i].clip.easeInDuration = made[i].strip.easeIn;
                    if (blendOut <= 0) made[i].clip.easeOutDuration = made[i].strip.easeOut;
                }
                ctx.director.SetGenericBinding(track, animator);
            }
            return holders;
        }

        static GameObject NewHolder(Context ctx, string name)
        {
            var go = new GameObject("Character: " + name);
            go.transform.SetParent(ctx.root, false);
            go.AddComponent<Animator>();
            return go;
        }

        /// <summary>The character .glb as a prefab, copied into the project first when it is outside Assets. Null without a glTF importer.</summary>
        static GameObject CharacterPrefab(Context ctx, string relative)
        {
            string path = string.IsNullOrEmpty(relative) ? null : SceneBundle.Resolve(ctx.full, relative);
            if (path == null || !File.Exists(path))
                return null;
            string stored = SceneImporter.StoredPath(path);
            if (!stored.StartsWith("Assets/"))
            {
                stored = SceneImporter.EnsureFolder(ctx.folder + "/Characters") + "/" + Path.GetFileName(path);
                File.Copy(path, SceneImporter.FullPath(stored), true);
                AssetDatabase.ImportAsset(stored, ImportAssetOptions.ForceSynchronousImport);
            }
            var prefab = AssetDatabase.LoadAssetAtPath<GameObject>(stored);
            if (prefab == null)
                TerraForgeNotices.Add($"Unity could not open {Path.GetFileName(path)}. Install a glTF importer (glTFast, com.unity.cloud.gltfast), then import the timeline again. A stand-in shape is used for now.");
            return prefab;
        }

        static Dictionary<string, AnimationClip> ClipsIn(GameObject prefab)
        {
            var d = new Dictionary<string, AnimationClip>();
            foreach (var clip in AssetDatabase.LoadAllAssetsAtPath(AssetDatabase.GetAssetPath(prefab)).OfType<AnimationClip>())
                if (!clip.name.StartsWith("__preview__") && !d.ContainsKey(clip.name))
                    d[clip.name] = clip;
            return d;
        }

        // ---------- objects and characters that move ----------

        static void MakeObjectTracks(Context ctx, Dictionary<long, GameObject> characters)
        {
            foreach (var o in ctx.file.objects)
            {
                string label = string.IsNullOrEmpty(o.name) ? o.target.name : o.name;
                GameObject target;
                if (o.target.IsCharacter)
                {
                    if (!characters.TryGetValue(o.target.id, out target))
                    {
                        // A move track for a character with no clip track: a stand-in to follow the path.
                        target = NewHolder(ctx, string.IsNullOrEmpty(o.target.name) ? "Character" : o.target.name);
                        var stand = GameObject.CreatePrimitive(PrimitiveType.Capsule);
                        stand.name = target.name + " stand-in";
                        stand.transform.SetParent(target.transform, false);
                        stand.transform.localPosition = new Vector3(0f, 1f, 0f);
                        characters[o.target.id] = target;
                    }
                }
                else
                {
                    TerraForgeObject tfo = ctx.plan.scene != null ? FindObject(ctx.plan.scene, o.target.id) : null;
                    if (tfo == null)
                        continue; // listed as left out in the preview
                    target = tfo.gameObject;
                }

                var animator = target.GetComponent<Animator>();
                if (animator == null) animator = Undo.AddComponent<Animator>(target);
                var clip = NewClip(ctx, label);
                SetCurve(clip, typeof(Transform), "m_LocalPosition.x", ctx, Get(o.curves, "position.x"), v => -v, -1f);
                SetCurve(clip, typeof(Transform), "m_LocalPosition.y", ctx, Get(o.curves, "position.y"), v => v, 1f);
                SetCurve(clip, typeof(Transform), "m_LocalPosition.z", ctx, Get(o.curves, "position.z"), v => v, 1f);
                // Turning about Y by y in TerraForge is -y in Unity. Keep any slope tilt the object has.
                Vector3 e = target.transform.localEulerAngles;
                SetConstant(clip, typeof(Transform), "localEulerAnglesRaw.x", ctx, o.target.IsCharacter ? 0f : e.x);
                SetCurve(clip, typeof(Transform), "localEulerAnglesRaw.y", ctx, Get(o.curves, "turn"), v => -v, -1f);
                SetConstant(clip, typeof(Transform), "localEulerAnglesRaw.z", ctx, o.target.IsCharacter ? 0f : e.z);
                var size = Get(o.curves, "size");
                foreach (string axis in new[] { "x", "y", "z" })
                    SetCurve(clip, typeof(Transform), "m_LocalScale." + axis, ctx, size, v => v, 1f);

                var track = ctx.timeline.CreateTrack<AnimationTrack>(null, label);
                track.trackOffset = TrackOffset.ApplyTransformOffsets;
                AddWholeClip(ctx, track, clip, label);
                ctx.director.SetGenericBinding(track, animator);
            }
        }

        // ---------- weather ----------

        static void MakeWeather(Context ctx)
        {
            var s = ctx.file.settings;
            if (s == null || ctx.plan.weather == null)
                return;
            var go = new GameObject("Timeline weather");
            go.transform.SetParent(ctx.root, false);
            var animator = go.AddComponent<Animator>();
            var driver = go.AddComponent<TerraForgeTimelineWeather>();
            driver.weather = ctx.plan.weather;
            driver.director = ctx.director;
            driver.driven = TerraForgeTimelineWeather.Driven.None;

            var clip = NewClip(ctx, string.IsNullOrEmpty(s.name) ? "Weather" : s.name);
            for (int i = 0; i < TerraForgeTimelineWeather.FieldNames.Length; i++)
            {
                string field = TerraForgeTimelineWeather.FieldNames[i];
                var keys = Get(s.curves, field);
                if (keys == null || keys.Count == 0)
                    continue;
                driver.driven |= (TerraForgeTimelineWeather.Driven)(1 << i);
                // Values go in as they are; the component wraps time of day and wind direction after evaluating.
                SetCurve(clip, typeof(TerraForgeTimelineWeather), field, ctx, keys, v => v, 1f);
                typeof(TerraForgeTimelineWeather).GetField(field).SetValue(driver, keys[0].v);
            }

            var track = ctx.timeline.CreateTrack<AnimationTrack>(null, string.IsNullOrEmpty(s.name) ? "Weather" : s.name);
            AddWholeClip(ctx, track, clip, "Weather");
            ctx.director.SetGenericBinding(track, animator);
        }

        // ---------- sound ----------

        /// <summary>
        /// One Audio Track per TerraForge sound track and place it plays from: strips that play from a
        /// placed sound go to that sound's Audio Source (heard with distance), the rest to one 2D
        /// "TerraForge Timeline Sound" source (heard everywhere). A Unity track has one source, so a
        /// TerraForge track whose strips play from different places becomes more than one Unity track.
        /// </summary>
        static void MakeAudio(Context ctx)
        {
            if (ctx.file.audio.Count == 0)
                return;
            var placed = TerraForgeFind.All<TerraForgeSound>();
            var clips = new Dictionary<string, AudioClip>();
            string assetFolder = ctx.folder + "/Sounds";
            AudioSource everywhere = null;

            foreach (var a in ctx.file.audio)
            {
                string label = string.IsNullOrEmpty(a.name) ? $"Sound {a.track}" : a.name;
                foreach (var group in a.clips.GroupBy(c => c.from.HasValue && placed.Any(p => p.id == c.from.Value) ? c.from : null))
                {
                    AudioSource source;
                    string trackName = label;
                    if (group.Key.HasValue)
                    {
                        var sound = placed.First(p => p.id == group.Key.Value);
                        source = sound.GetComponent<AudioSource>();
                        trackName = $"{label} (from {sound.name})";
                    }
                    else
                    {
                        if (everywhere == null)
                        {
                            var go = new GameObject("TerraForge Timeline Sound");
                            go.transform.SetParent(ctx.root, false);
                            everywhere = go.AddComponent<AudioSource>();
                            everywhere.playOnAwake = false;
                            everywhere.spatialBlend = 0f;
                        }
                        source = everywhere;
                    }

                    var track = ctx.timeline.CreateTrack<AudioTrack>(null, trackName);
                    float loudest = 0f;
                    bool noClipVolume = false;
                    foreach (var s in group.OrderBy(s => s.start))
                    {
                        AudioClip clip = SoundImporter.ClipFor(SceneBundle.Resolve(ctx.full, s.file), assetFolder, clips);
                        if (clip == null)
                            continue; // listed as left out in the preview, or a notice says why
                        TimelineClip tc = track.CreateClip(clip);
                        tc.displayName = Path.GetFileNameWithoutExtension(s.file);
                        if (tc.asset is AudioPlayableAsset ap)
                            ap.loop = s.loop;
                        tc.start = s.start;
                        tc.duration = Math.Max(0.01, s.duration);
                        tc.clipIn = s.clipIn;
                        tc.easeInDuration = Math.Max(0, s.fadeIn);
                        tc.easeOutDuration = Math.Max(0, s.fadeOut);
                        float volume = Mathf.Clamp01(s.volume);
                        loudest = Mathf.Max(loudest, volume);
                        if (!SetSerialized(tc.asset, "m_ClipProperties.volume", volume))
                            noClipVolume = true;
                    }
                    // Timeline keeps a volume per clip (m_ClipProperties) and per track (m_TrackProperties), but
                    // neither is public API. If this Timeline has no clip volume, the track plays every clip at
                    // the loudest clip's volume: quieter strips come out too loud.
                    if (noClipVolume)
                        SetSerialized(track, "m_TrackProperties.volume", loudest);
                    ctx.director.SetGenericBinding(track, source);
                }
            }
        }

        /// <summary>Sets a float Unity saves but doesn't make public. False when this Unity has no such field.</summary>
        static bool SetSerialized(UnityEngine.Object target, string path, float value)
        {
            if (target == null)
                return false;
            var so = new SerializedObject(target);
            var prop = so.FindProperty(path);
            if (prop == null || prop.propertyType != SerializedPropertyType.Float)
                return false;
            prop.floatValue = value;
            so.ApplyModifiedPropertiesWithoutUndo();
            return true;
        }

        // ---------- clips and curves ----------

        static List<TimelineFile.Key> Get(Dictionary<string, List<TimelineFile.Key>> curves, string name) =>
            curves.TryGetValue(name, out var k) ? k : null;

        static AnimationClip NewClip(Context ctx, string name)
        {
            var clip = new AnimationClip { name = name, frameRate = ctx.file.fps > 0 ? ctx.file.fps : 30f };
            AssetDatabase.AddObjectToAsset(clip, ctx.timeline);
            return clip;
        }

        /// <summary>One clip from 0 to the timeline's end. Non-looping clips hold their last frame.</summary>
        static void AddWholeClip(Context ctx, AnimationTrack track, AnimationClip clip, string label)
        {
            TimelineClip tc = track.CreateClip(clip);
            tc.displayName = label;
            tc.start = 0;
            tc.duration = Math.Max(0.01, ctx.file.length);
            if (tc.asset is AnimationPlayableAsset ap)
                ap.loop = AnimationPlayableAsset.LoopMode.Off;
        }

        static void SetCurve(AnimationClip clip, Type type, string property, Context ctx,
            List<TimelineFile.Key> keys, Func<float, float> value, float slopeSign)
        {
            if (keys == null || keys.Count == 0)
                return;
            AnimationUtility.SetEditorCurve(clip, EditorCurveBinding.FloatCurve("", type, property),
                BuildCurve(keys, value, slopeSign, ctx.file.length));
        }

        static void SetConstant(AnimationClip clip, Type type, string property, Context ctx, float v)
        {
            var curve = new AnimationCurve(new Keyframe(0f, v, 0f, 0f), new Keyframe(Math.Max(0.01f, ctx.file.length), v, 0f, 0f));
            AnimationUtility.SetEditorCurve(clip, EditorCurveBinding.FloatCurve("", type, property), curve);
        }

        /// <summary>
        /// A Unity curve that plays the TerraForge keys exactly: <c>new Keyframe(t, v, in, out)</c> per key,
        /// with the value and slopes turned into Unity's axes, and an endless out-slope after a "hold" key.
        /// Flat keys are added at 0 and at the end so the clip covers the whole timeline.
        /// </summary>
        public static AnimationCurve BuildCurve(List<TimelineFile.Key> keys, Func<float, float> value, float slopeSign, float length)
        {
            var frames = new List<Keyframe>();
            foreach (var k in keys)
            {
                float outSlope = k.Hold ? float.PositiveInfinity : k.outSlope * slopeSign;
                frames.Add(new Keyframe(k.t, value(k.v), k.inSlope * slopeSign, outSlope));
            }
            // Before the first key and after the last one TerraForge holds the value: pad with flat steps.
            if (frames[0].time > 0f)
                frames.Insert(0, new Keyframe(0f, frames[0].value, 0f, float.PositiveInfinity));
            var last = frames[frames.Count - 1];
            if (last.time < length)
            {
                last.outTangent = float.PositiveInfinity;
                frames[frames.Count - 1] = last;
                frames.Add(new Keyframe(length, last.value, 0f, 0f));
            }
            var curve = new AnimationCurve(frames.ToArray())
            {
                preWrapMode = WrapMode.ClampForever,
                postWrapMode = WrapMode.ClampForever,
            };
            return curve;
        }
    }
}
