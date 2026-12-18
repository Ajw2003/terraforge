using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using UnityEditor;
using TerraForge.Weather;
using UnityEngine;
using UnityEngine.Playables;
using UnityEngine.Timeline;

namespace TerraForge.EditorTools
{
    /// <summary>How a value travels from a key to the next one, as in TerraForge's timeline.</summary>
    public enum KeyEase { Smooth, Steady, SmoothStart, SmoothStop, Hold }

    /// <summary>
    /// Making Unity Timelines the way TerraForge's Animate mode does: move tracks with keys, character
    /// clip tracks, cameras and cuts, and a sky and weather track. Keys go into one Animation Clip per
    /// track that spans the timeline, so Unity's Timeline and Animation windows can edit them too.
    /// </summary>
    public static class TimelineKeys
    {
        public const string Folder = "Assets/TerraForge/Timelines";
        const string MovesSuffix = " moves";
        const string ClipsSuffix = " clips";
        const string PoseSuffix = " pose keys";
        const string WeatherTrack = "Sky and weather";

        public static string Label(KeyEase e)
        {
            switch (e)
            {
                case KeyEase.Steady: return "Steady";
                case KeyEase.SmoothStart: return "Smooth start";
                case KeyEase.SmoothStop: return "Smooth stop";
                case KeyEase.Hold: return "Hold, then jump";
                default: return "Smooth start and stop";
            }
        }

        public static string Help(KeyEase e)
        {
            switch (e)
            {
                case KeyEase.Steady: return "Moves at the same speed through this key.";
                case KeyEase.SmoothStart: return "Leaves this key gently and speeds up.";
                case KeyEase.SmoothStop: return "Slows down gently into this key.";
                case KeyEase.Hold: return "Stays still after this key, then jumps to the next.";
                default: return "Slows down gently into this key and speeds up gently after it.";
            }
        }

        // ---------- timelines ----------

        public static PlayableDirector[] Directors() =>
            TerraForgeFind.All<PlayableDirector>().Where(d => d.playableAsset is TimelineAsset).OrderBy(d => d.name).ToArray();

        public static PlayableDirector MakeTimeline(string name, float seconds)
        {
            SkeletonMaker.EnsureFolder(Folder);
            var asset = ScriptableObject.CreateInstance<TimelineAsset>();
            asset.name = name;
            asset.editorSettings.frameRate = 30;
            asset.durationMode = TimelineAsset.DurationMode.FixedLength;
            asset.fixedDuration = Mathf.Max(1f, seconds);
            AssetDatabase.CreateAsset(asset, AssetDatabase.GenerateUniqueAssetPath($"{Folder}/{SkeletonMaker.Safe(name)}.playable"));
            var go = new GameObject(name);
            Undo.RegisterCreatedObjectUndo(go, "Make timeline");
            var director = go.AddComponent<PlayableDirector>();
            director.playableAsset = asset;
            director.playOnAwake = true;
            director.extrapolationMode = DirectorWrapMode.Hold;
            return director;
        }

        static TimelineAsset Asset(PlayableDirector d) => d.playableAsset as TimelineAsset;

        static bool IsKeyTrack(TrackAsset t) => t.name.EndsWith(MovesSuffix) || t.name.EndsWith(PoseSuffix) || t.name == WeatherTrack;

        /// <summary>
        /// Makes the timeline at least this long, and stretches the key clips to the end with it, so
        /// keyed things hold their last key instead of jumping back when their clip runs out.
        /// </summary>
        static void Grow(PlayableDirector director, double until)
        {
            var asset = Asset(director);
            if (asset.durationMode == TimelineAsset.DurationMode.FixedLength && asset.fixedDuration < until)
            {
                Undo.RecordObject(asset, "Make timeline longer");
                asset.fixedDuration = until;
            }
            double end = Math.Max(until, asset.duration);
            foreach (var track in asset.GetOutputTracks().Where(IsKeyTrack))
                foreach (var c in track.GetClips())
                    if (c.animationClip != null && c.start <= 1e-6 && c.end < end) c.duration = end - c.start;
        }

        // ---------- tracks ----------

        public static IEnumerable<(TrackAsset track, UnityEngine.Object bound)> Tracks(PlayableDirector director) =>
            Asset(director).GetOutputTracks().Select(t => (t, director.GetGenericBinding(t)));

        static AnimationTrack FindTrack(PlayableDirector director, Animator animator, string suffix) =>
            Asset(director).GetOutputTracks().OfType<AnimationTrack>()
                .FirstOrDefault(t => t.name.EndsWith(suffix) && director.GetGenericBinding(t.isSubTrack ? t.parent as TrackAsset : t) as Animator == animator);

        static Animator AnimatorOn(GameObject go)
        {
            var a = go.GetComponent<Animator>();
            if (a == null) a = Undo.AddComponent<Animator>(go);
            return a;
        }

        /// <summary>
        /// The object a move track drives. A character that plays clips gets an outer holder to move,
        /// as TerraForge's Unity export does, so moving never fights its clips.
        /// </summary>
        public static GameObject MoverFor(GameObject go)
        {
            var own = go.GetComponent<Animator>();
            bool character = go.GetComponent<TerraForgeRig>() != null || (own != null && (own.avatar != null || own.runtimeAnimatorController != null));
            if (!character) return go;
            if (go.transform.parent != null && go.transform.parent.name == go.name + " mover") return go.transform.parent.gameObject;
            var holder = new GameObject(go.name + " mover");
            Undo.RegisterCreatedObjectUndo(holder, "Make mover");
            holder.transform.SetParent(go.transform.parent, false);
            holder.transform.SetPositionAndRotation(go.transform.position, go.transform.rotation);
            holder.transform.SetSiblingIndex(go.transform.GetSiblingIndex());
            Undo.SetTransformParent(go.transform, holder.transform, "Make mover");
            return holder;
        }

        /// <summary>The clip holding a track's keys, made when missing, spanning the timeline.</summary>
        static (AnimationClip clip, TimelineClip tc) KeyClip(PlayableDirector director, AnimationTrack track, string label)
        {
            var tc = track.GetClips().FirstOrDefault(c => c.animationClip != null);
            if (tc != null) return (tc.animationClip, tc);
            var asset = Asset(director);
            var clip = new AnimationClip { name = label, frameRate = (float)asset.editorSettings.frameRate };
            AssetDatabase.AddObjectToAsset(clip, asset);
            tc = track.CreateClip(clip);
            tc.displayName = label;
            tc.start = 0;
            tc.duration = Math.Max(asset.duration, 1.0);
            Grow(director, tc.end);
            return (clip, tc);
        }

        static AnimationTrack MovesTrack(PlayableDirector director, GameObject mover)
        {
            var animator = AnimatorOn(mover);
            var track = FindTrack(director, animator, MovesSuffix);
            if (track != null) return track;
            Undo.RecordObject(Asset(director), "Add move track");
            track = Asset(director).CreateTrack<AnimationTrack>(null, mover.name + MovesSuffix);
            Undo.RecordObject(director, "Add move track");
            director.SetGenericBinding(track, animator);
            return track;
        }

        // ---------- keys ----------

        static void Key(PlayableDirector director, TimelineClip tc, AnimationClip clip, string path, Type type, string property, double time, float value, KeyEase ease, bool angle)
        {
            float local = (float)((time - tc.start) * tc.timeScale + tc.clipIn);
            var binding = EditorCurveBinding.FloatCurve(path, type, property);
            var curve = AnimationUtility.GetEditorCurve(clip, binding) ?? new AnimationCurve();
            if (angle)
            {
                // Turn the shortest way from the key before.
                int before = -1;
                for (int k = 0; k < curve.length; k++) if (curve[k].time < local - 1e-4f) before = k;
                if (before >= 0) value = curve[before].value + Mathf.DeltaAngle(curve[before].value, value);
            }
            int existing = -1;
            for (int k = 0; k < curve.length; k++) if (Mathf.Abs(curve[k].time - local) < 1e-4f) existing = k;
            int index = existing >= 0 ? curve.MoveKey(existing, new Keyframe(local, value)) : curve.AddKey(new Keyframe(local, value));
            if (index < 0) return;
            SetEase(curve, index, ease);
            AnimationUtility.SetEditorCurve(clip, binding, curve);
            if (time > tc.end) { tc.duration = time - tc.start + 0.001; Grow(director, tc.end); }
        }

        static void SetEase(AnimationCurve curve, int k, KeyEase ease)
        {
            var left = AnimationUtility.TangentMode.ClampedAuto;
            var right = AnimationUtility.TangentMode.ClampedAuto;
            bool flatLeft = false, flatRight = false;
            switch (ease)
            {
                case KeyEase.Smooth: left = right = AnimationUtility.TangentMode.Free; flatLeft = flatRight = true; break;
                case KeyEase.Steady: left = right = AnimationUtility.TangentMode.Linear; break;
                case KeyEase.SmoothStart: left = AnimationUtility.TangentMode.Linear; right = AnimationUtility.TangentMode.Free; flatRight = true; break;
                case KeyEase.SmoothStop: left = AnimationUtility.TangentMode.Free; flatLeft = true; right = AnimationUtility.TangentMode.Linear; break;
                case KeyEase.Hold: right = AnimationUtility.TangentMode.Constant; break;
            }
            var key = curve[k];
            if (flatLeft) key.inTangent = 0f;
            if (flatRight) key.outTangent = 0f;
            curve.MoveKey(k, key);
            AnimationUtility.SetKeyBroken(curve, k, true);
            AnimationUtility.SetKeyLeftTangentMode(curve, k, left);
            AnimationUtility.SetKeyRightTangentMode(curve, k, right);
        }

        /// <summary>Key where an object is now (and a camera's zoom), at the director's time. Returns what happened.</summary>
        public static string KeyObject(PlayableDirector director, GameObject go, KeyEase ease)
        {
            var mover = MoverFor(go);
            var track = MovesTrack(director, mover);
            var (clip, tc) = KeyClip(director, track, "Moves");
            Undo.RegisterCompleteObjectUndo(clip, "Key position");
            double t = director.time;
            var tr = mover.transform;
            Key(director, tc, clip, "", typeof(Transform), "m_LocalPosition.x", t, tr.localPosition.x, ease, false);
            Key(director, tc, clip, "", typeof(Transform), "m_LocalPosition.y", t, tr.localPosition.y, ease, false);
            Key(director, tc, clip, "", typeof(Transform), "m_LocalPosition.z", t, tr.localPosition.z, ease, false);
            var e = tr.localEulerAngles;
            Key(director, tc, clip, "", typeof(Transform), "localEulerAnglesRaw.x", t, e.x, ease, true);
            Key(director, tc, clip, "", typeof(Transform), "localEulerAnglesRaw.y", t, e.y, ease, true);
            Key(director, tc, clip, "", typeof(Transform), "localEulerAnglesRaw.z", t, e.z, ease, true);
            if (tr.localScale != Vector3.one || AnimationUtility.GetEditorCurve(clip, EditorCurveBinding.FloatCurve("", typeof(Transform), "m_LocalScale.x")) != null)
            {
                Key(director, tc, clip, "", typeof(Transform), "m_LocalScale.x", t, tr.localScale.x, ease, false);
                Key(director, tc, clip, "", typeof(Transform), "m_LocalScale.y", t, tr.localScale.y, ease, false);
                Key(director, tc, clip, "", typeof(Transform), "m_LocalScale.z", t, tr.localScale.z, ease, false);
            }
            var cam = mover.GetComponent<Camera>();
            if (cam != null) Key(director, tc, clip, "", typeof(Camera), "field of view", t, cam.fieldOfView, ease, false);
            string moved = mover == go ? go.name : $"{go.name} (through {mover.name}, so its clips still play)";
            return $"Keyed where {moved} is at {Clock(t)}.";
        }

        /// <summary>Key every bone of a character's pose at the director's time.</summary>
        public static string KeyPose(PlayableDirector director, TerraForgeRig rig, KeyEase ease)
        {
            var animator = rig.GetComponentInChildren<Animator>();
            if (animator == null) animator = Undo.AddComponent<Animator>(rig.gameObject);
            var clips = FindTrack(director, animator, ClipsSuffix);
            AnimationTrack track = FindTrack(director, animator, PoseSuffix);
            if (track == null)
            {
                Undo.RecordObject(Asset(director), "Add pose track");
                if (clips != null) track = Asset(director).CreateTrack<AnimationTrack>(clips, rig.name + PoseSuffix);
                else
                {
                    track = Asset(director).CreateTrack<AnimationTrack>(null, rig.name + PoseSuffix);
                    Undo.RecordObject(director, "Add pose track");
                    director.SetGenericBinding(track, animator);
                }
            }
            var (clip, tc) = KeyClip(director, track, "Pose keys");
            Undo.RegisterCompleteObjectUndo(clip, "Key pose");
            double t = director.time;
            if (animator.isHuman && animator.avatar != null)
            {
                using (var handler = new HumanPoseHandler(animator.avatar, animator.transform))
                {
                    var pose = new HumanPose();
                    handler.GetHumanPose(ref pose);
                    var names = HumanTrait.MuscleName;
                    for (int m = 0; m < names.Length && m < pose.muscles.Length; m++)
                        Key(director, tc, clip, "", typeof(Animator), Poses.MuscleProperty(names[m]), t, pose.muscles[m], ease, false);
                    string[] rootNames = { "RootT.x", "RootT.y", "RootT.z", "RootQ.x", "RootQ.y", "RootQ.z", "RootQ.w" };
                    float[] rootValues = { pose.bodyPosition.x, pose.bodyPosition.y, pose.bodyPosition.z, pose.bodyRotation.x, pose.bodyRotation.y, pose.bodyRotation.z, pose.bodyRotation.w };
                    for (int c = 0; c < 7; c++) Key(director, tc, clip, "", typeof(Animator), rootNames[c], t, rootValues[c], ease, false);
                }
                return $"Keyed {rig.name}'s pose at {Clock(t)} as Humanoid muscles.";
            }
            int count = 0;
            foreach (var bone in rig.bones)
            {
                if (bone == null || !bone.IsChildOf(animator.transform) || bone == animator.transform) continue;
                string path = AnimationUtility.CalculateTransformPath(bone, animator.transform);
                var e = bone.localEulerAngles;
                Key(director, tc, clip, path, typeof(Transform), "localEulerAnglesRaw.x", t, e.x, ease, true);
                Key(director, tc, clip, path, typeof(Transform), "localEulerAnglesRaw.y", t, e.y, ease, true);
                Key(director, tc, clip, path, typeof(Transform), "localEulerAnglesRaw.z", t, e.z, ease, true);
                count++;
            }
            var root = rig.bones.FirstOrDefault(b => b != null && b != animator.transform && b.IsChildOf(animator.transform));
            if (root != null)
            {
                string path = AnimationUtility.CalculateTransformPath(root, animator.transform);
                Key(director, tc, clip, path, typeof(Transform), "m_LocalPosition.x", t, root.localPosition.x, ease, false);
                Key(director, tc, clip, path, typeof(Transform), "m_LocalPosition.y", t, root.localPosition.y, ease, false);
                Key(director, tc, clip, path, typeof(Transform), "m_LocalPosition.z", t, root.localPosition.z, ease, false);
            }
            return $"Keyed {count} bones of {rig.name}'s pose at {Clock(t)}.";
        }

        /// <summary>Key the sky and weather as they are now.</summary>
        public static string KeyWeather(PlayableDirector director, KeyEase ease)
        {
            var weather = TerraForgeFind.All<TerraForgeWeather>().FirstOrDefault();
            if (weather == null) return "There is no TerraForge sky and weather in the scene. Add it on the Sky and weather page first.";
            var driver = TerraForgeFind.All<TerraForgeTimelineWeather>().FirstOrDefault(d => d.director == director);
            if (driver == null)
            {
                var go = new GameObject("Timeline weather");
                Undo.RegisterCreatedObjectUndo(go, "Add weather track");
                go.transform.SetParent(director.transform, false);
                go.AddComponent<Animator>();
                driver = go.AddComponent<TerraForgeTimelineWeather>();
                driver.weather = weather;
                driver.director = director;
            }
            Undo.RecordObject(driver, "Key weather");
            driver.driven = TerraForgeTimelineWeather.Driven.All;
            var s = weather.settings ?? new WeatherSettings();
            float[] values = { s.time_of_day, s.clouds, s.fog, s.fog_height, s.rain, s.snow, s.wind_speed, s.wind_from, s.gusts };
            var animator = AnimatorOn(driver.gameObject);
            var track = FindTrack(director, animator, " weather");
            if (track == null)
            {
                Undo.RecordObject(Asset(director), "Add weather track");
                track = Asset(director).CreateTrack<AnimationTrack>(null, WeatherTrack);
                track.name = WeatherTrack;
                Undo.RecordObject(director, "Add weather track");
                director.SetGenericBinding(track, animator);
            }
            var (clip, tc) = KeyClip(director, track, "Weather");
            Undo.RegisterCompleteObjectUndo(clip, "Key weather");
            for (int i = 0; i < values.Length; i++)
            {
                typeof(TerraForgeTimelineWeather).GetField(TerraForgeTimelineWeather.FieldNames[i]).SetValue(driver, values[i]);
                Key(director, tc, clip, "", typeof(TerraForgeTimelineWeather), TerraForgeTimelineWeather.FieldNames[i], director.time, values[i], ease, false);
            }
            return $"Keyed the sky and weather at {Clock(director.time)}. Change the weather, move the playhead and key again.";
        }

        /// <summary>The times of every key in the track clips that drive this object.</summary>
        public static List<double> KeyTimes(PlayableDirector director, GameObject go)
        {
            var times = new SortedSet<double>();
            foreach (var (tc, _) in KeyClipsFor(director, go))
                foreach (var b in AnimationUtility.GetCurveBindings(tc.animationClip))
                    foreach (var k in AnimationUtility.GetEditorCurve(tc.animationClip, b).keys)
                        times.Add(Math.Round(tc.start + (k.time - tc.clipIn) / tc.timeScale, 3));
            return times.ToList();
        }

        static IEnumerable<(TimelineClip tc, AnimationTrack track)> KeyClipsFor(PlayableDirector director, GameObject go)
        {
            var candidates = new List<GameObject> { go };
            if (go.transform.parent != null && go.transform.parent.name == go.name + " mover") candidates.Add(go.transform.parent.gameObject);
            var animators = candidates.Select(c => c.GetComponentInChildren<Animator>()).Where(a => a != null).Distinct().ToList();
            foreach (var track in Asset(director).GetOutputTracks().OfType<AnimationTrack>())
            {
                if (!(track.name.EndsWith(MovesSuffix) || track.name.EndsWith(PoseSuffix) || track.name == WeatherTrack)) continue;
                var owner = track.isSubTrack ? track.parent as TrackAsset : track;
                if (!(director.GetGenericBinding(owner) is Animator a) || !animators.Contains(a)) continue;
                foreach (var tc in track.GetClips().Where(c => c.animationClip != null)) yield return (tc, track);
            }
        }

        /// <summary>Take away the keys at the director's time from the tracks that drive this object.</summary>
        public static int DeleteKeys(PlayableDirector director, GameObject go)
        {
            int removed = 0;
            foreach (var (tc, _) in KeyClipsFor(director, go).ToList())
            {
                var clip = tc.animationClip;
                float local = (float)((director.time - tc.start) * tc.timeScale + tc.clipIn);
                Undo.RegisterCompleteObjectUndo(clip, "Delete keys");
                foreach (var b in AnimationUtility.GetCurveBindings(clip))
                {
                    var curve = AnimationUtility.GetEditorCurve(clip, b);
                    for (int k = curve.length - 1; k >= 0; k--)
                        if (Mathf.Abs(curve[k].time - local) < 0.5f / Mathf.Max(1f, clip.frameRate)) { curve.RemoveKey(k); removed++; }
                    AnimationUtility.SetEditorCurve(clip, b, curve.length > 0 ? curve : null);
                }
            }
            return removed;
        }

        // ---------- character clips ----------

        public static string AddCharacterClip(PlayableDirector director, Animator animator, AnimationClip clip, double crossFade)
        {
            var track = FindTrack(director, animator, ClipsSuffix);
            if (track == null)
            {
                Undo.RecordObject(Asset(director), "Add clip track");
                track = Asset(director).CreateTrack<AnimationTrack>(null, animator.name + ClipsSuffix);
                Undo.RecordObject(director, "Add clip track");
                director.SetGenericBinding(track, animator);
            }
            Undo.RecordObject(track, "Add clip");
            var last = track.GetClips().OrderBy(c => c.end).LastOrDefault();
            var tc = track.CreateClip(clip);
            double start = director.time;
            if (last != null && last.end > start - 1e-3 && last.start < start) start = Math.Max(last.start + 0.1, last.end - crossFade);
            tc.start = start;
            tc.displayName = clip.name;
            if (last != null && start < last.end)
            {
                double overlap = last.end - start;
                tc.blendInDuration = overlap;
                last.blendOutDuration = overlap;
            }
            Grow(director, tc.end);
            return $"Added {clip.name} at {Clock(start)}{(last != null && start < last.end ? ", fading from " + last.displayName : "")}.";
        }

        // ---------- cameras ----------

        public static Camera AddCamera(PlayableDirector director, KeyEase ease)
        {
            int n = TerraForgeFind.All<Camera>().Count(c => c.name.StartsWith("Shot camera")) + 1;
            var go = new GameObject($"Shot camera {n}");
            Undo.RegisterCreatedObjectUndo(go, "Add camera");
            go.transform.SetParent(director.transform, false);
            var view = SceneView.lastActiveSceneView;
            if (view != null) go.transform.SetPositionAndRotation(view.camera.transform.position, view.camera.transform.rotation);
            var cam = go.AddComponent<Camera>();
            cam.depth = 10;
            cam.nearClipPlane = 0.1f;
            cam.farClipPlane = 5000f;
            if (view != null) cam.fieldOfView = view.camera.fieldOfView;
            go.AddComponent<Animator>();
            KeyObject(director, go, ease);
            CutTo(director, cam);
            return cam;
        }

        public static string AddCut(PlayableDirector director, Camera cam, double start, double length)
        {
            var asset = Asset(director);
            var track = asset.GetOutputTracks().OfType<ActivationTrack>().FirstOrDefault(t => director.GetGenericBinding(t) as GameObject == cam.gameObject);
            if (track == null)
            {
                Undo.RecordObject(asset, "Add shot");
                track = asset.CreateTrack<ActivationTrack>(null, "Shots: " + cam.name);
                track.postPlaybackState = ActivationTrack.PostPlaybackState.Revert;
                Undo.RecordObject(director, "Add shot");
                director.SetGenericBinding(track, cam.gameObject);
                Undo.RecordObject(cam.gameObject, "Add shot");
                cam.gameObject.SetActive(false);
            }
            Undo.RecordObject(track, "Add shot");
            var tc = track.CreateDefaultClip();
            tc.start = start;
            tc.duration = Math.Max(1.0 / 30.0, length);
            tc.displayName = cam.name;
            Grow(director, tc.end);
            return $"{cam.name} shows from {Clock(start)} to {Clock(tc.end)}.";
        }

        /// <summary>The shot cameras this timeline cuts between.</summary>
        public static List<Camera> ShotCameras(PlayableDirector director) =>
            Asset(director).GetOutputTracks().OfType<ActivationTrack>()
                .Select(t => director.GetGenericBinding(t) as GameObject).Where(g => g != null)
                .Select(g => g.GetComponent<Camera>()).Where(c => c != null).Distinct().ToList();

        /// <summary>The camera showing at a time, if any.</summary>
        public static Camera CameraAt(PlayableDirector director, double time)
        {
            foreach (var track in Asset(director).GetOutputTracks().OfType<ActivationTrack>())
            {
                if (!track.GetClips().Any(c => c.start <= time + 1e-6 && c.end > time + 1e-6)) continue;
                var g = director.GetGenericBinding(track) as GameObject;
                if (g == null) continue;
                var cam = g.GetComponent<Camera>();
                if (cam != null) return cam;
            }
            return null;
        }

        /// <summary>
        /// Cut to a camera at the director's time, as TerraForge's cut does: the shot showing now ends
        /// here, and this camera shows until the next cut or the end.
        /// </summary>
        public static string CutTo(PlayableDirector director, Camera cam)
        {
            var asset = Asset(director);
            double t = director.time;
            double next = asset.duration;
            var shots = asset.GetOutputTracks().OfType<ActivationTrack>().Where(tr => { var g = director.GetGenericBinding(tr) as GameObject; return g != null && g.GetComponent<Camera>() != null; }).ToList();
            Undo.RecordObject(asset, "Cut");
            foreach (var track in shots)
            {
                Undo.RecordObject(track, "Cut");
                foreach (var c in track.GetClips().ToList())
                {
                    if (c.start > t + 1e-6) { next = Math.Min(next, c.start); continue; }
                    if (c.end <= t + 1e-6) continue;
                    if (t - c.start < 1.0 / 60.0) asset.DeleteClip(c);
                    else c.duration = t - c.start;
                }
            }
            if (next <= t + 1e-6) next = t + 1.0;
            return AddCut(director, cam, t, next - t);
        }

        public static string Clock(double seconds)
        {
            int m = (int)(seconds / 60);
            double s = seconds - m * 60;
            return m > 0 ? $"{m}:{s:00.00}" : $"{s:0.00} s";
        }
    }
}
