using System;
using System.Collections.Generic;
using System.Linq;
using TerraForge.Weather;
using UnityEditor;
using UnityEditor.Timeline;
using UnityEngine;
using UnityEngine.Playables;
using UnityEngine.Timeline;
using UnityEngine.UIElements;

namespace TerraForge.EditorTools
{
    /// <summary>
    /// The Animate page: TerraForge's Animate mode on top of Unity's Timeline. Make a timeline, move
    /// the playhead, key where objects are (with TerraForge's ease choices), key a character's pose,
    /// add character clips, add cameras and cut between them, and key the sky and weather. Everything
    /// lands as ordinary Timeline tracks and Animation Clips, so Unity's own windows edit it too.
    /// </summary>
    public partial class TerraForgeWindow
    {
        const string RecorderPackage = "com.unity.recorder";
        static bool RecorderInstalled => Type.GetType("UnityEditor.Recorder.RecorderWindow, Unity.Recorder.Editor") != null;

        PlayableDirector animDirector;
        KeyEase keyEase = KeyEase.Smooth;
        string newTimelineName = "My timeline";
        float newTimelineLength = 10f;
        AnimationClip clipToAdd;
        float clipFade = 0.3f;

        PlayableDirector CurrentDirector()
        {
            if (animDirector != null && animDirector.playableAsset is TimelineAsset) return animDirector;
            var inspected = TimelineEditor.inspectedDirector;
            if (inspected != null && inspected.playableAsset is TimelineAsset) return animDirector = inspected;
            var all = TimelineKeys.Directors();
            return animDirector = all.Length > 0 ? all[0] : null;
        }

        string AnimateSignature()
        {
            var d = CurrentDirector();
            var go = Selection.activeGameObject;
            if (d == null) return "none|" + TimelineKeys.Directors().Length;
            var asset = (TimelineAsset)d.playableAsset;
            int tracks = asset.GetOutputTracks().Count();
            int clips = asset.GetOutputTracks().Sum(t => t.GetClips().Count());
            int keys = go != null ? TimelineKeys.KeyTimes(d, go).Count : -1;
            return string.Join("|", d.GetHashCode(), TimelineKeys.Directors().Length, tracks, clips, go != null ? go.GetHashCode() : 0, keys,
                RecorderInstalled, EditorApplication.isPlaying, (int)keyEase);
        }

        void SetTime(PlayableDirector d, double t)
        {
            if (d == null) return;
            d.time = Math.Max(0, Math.Min(t, d.duration));
            d.Evaluate();
            TimelineEditor.Refresh(RefreshReason.WindowNeedsRedraw);
            SceneView.RepaintAll();
        }

        void AfterTimelineChange(PlayableDirector d, string message)
        {
            if (d != null)
            {
                EditorUtility.SetDirty(d.playableAsset);
                d.RebuildGraph();
                d.Evaluate();
            }
            TimelineEditor.Refresh(RefreshReason.ContentsAddedOrRemoved | RefreshReason.ContentsModified);
            SceneView.RepaintAll();
            status = message;
            RebuildPage();
        }

        VisualElement AnimatePage()
        {
            var page = new VisualElement();
            var d = CurrentDirector();
            page.Add(TimelinePickSection(d));
            if (d == null) return page;
            page.Add(TfUi.Space(6));
            page.Add(PlayheadCard(d));
            page.Add(TfUi.Space(6));
            page.Add(KeysSection(d));
            page.Add(ClipsOnTimelineSection(d));
            page.Add(CamerasSection(d));
            page.Add(WeatherKeysSection(d));
            page.Add(TracksSection(d));
            page.Add(RenderSection());
            return page;
        }

        // ---------- which timeline ----------

        VisualElement TimelinePickSection(PlayableDirector d)
        {
            var p = TfUi.Pal;
            var card = TfUi.Card();
            card.Add(TfUi.Text("Your timeline", TfUi.HeadingSize, p.text, bold: true));
            var all = TimelineKeys.Directors();
            if (all.Length > 0)
            {
                var names = all.Select(x => x.name).ToList();
                int index = Math.Max(0, Array.IndexOf(all, d));
                card.Add(TfUi.Choice("Timeline", "The timeline that this page keys into. Each one is a Timeline asset played by an object in the scene.", names, index, i =>
                {
                    animDirector = all[i];
                    Selection.activeGameObject = animDirector.gameObject;
                    RebuildPage();
                }));
                card.Add(TfUi.Space(4));
            }
            else
            {
                card.Add(TfUi.Hint("A timeline holds everything that changes over time: objects moving, characters playing clips, camera cuts and the weather."));
                card.Add(TfUi.Space(4));
            }

            var name = new TextField("New timeline name") { value = newTimelineName, tooltip = "What to call a new timeline." };
            name.RegisterValueChangedCallback(e => newTimelineName = e.newValue);
            card.Add(name);
            card.Add(TfUi.Slider("Length (seconds)", "How long a new timeline runs. It grows by itself when you key past the end.", 1f, 120f, newTimelineLength, v => newTimelineLength = v));
            var row = TfUi.Row(6);
            TfUi.Add(row,
                TfUi.Button("Make a new timeline", "Makes a Timeline asset in Assets/TerraForge/Timelines and an object that plays it. You can undo this.", () =>
                {
                    animDirector = TimelineKeys.MakeTimeline(string.IsNullOrWhiteSpace(newTimelineName) ? "My timeline" : newTimelineName.Trim(), newTimelineLength);
                    Selection.activeGameObject = animDirector.gameObject;
                    AfterTimelineChange(animDirector, $"Made {animDirector.name}, {newTimelineLength:0} seconds long.");
                }, all.Length == 0 ? TfButtonStyle.Primary : TfButtonStyle.Normal, TfIcon.Play),
                TfUi.Button("Open the Timeline window", "Opens Unity's Timeline window, where you can drag clips and keys and scrub with a live preview.", () =>
                {
                    if (d != null) Selection.activeGameObject = d.gameObject;
                    if (!EditorApplication.ExecuteMenuItem("Window/Sequencing/Timeline")) status = "Unity's Timeline window could not be opened from here. It is under Window > Sequencing > Timeline.";
                }, TfButtonStyle.Quiet, TfIcon.Arrow),
                TfUi.Button("Bring in a TerraForge timeline", "Goes to the Import and save page, where a timeline.json from TerraForge becomes a Unity Timeline.", () => GoTo(Page.Scene), TfButtonStyle.Quiet, TfIcon.Import));
            row.style.flexWrap = Wrap.Wrap;
            card.Add(TfUi.Space(6));
            card.Add(row);
            return card;
        }

        // ---------- the playhead ----------

        VisualElement PlayheadCard(PlayableDirector d)
        {
            var p = TfUi.Pal;
            var card = TfUi.Card();
            var readout = TfUi.Text("", TfUi.HeadingSize, p.text, bold: true);
            var showing = TfUi.Hint("");
            card.Add(TfUi.Text("Playhead", TfUi.BodySize, p.text2, bold: true));
            card.Add(readout);
            card.Add(showing);
            void ShowTime()
            {
                if (d == null) return;
                readout.text = $"{TimelineKeys.Clock(d.time)} of {TimelineKeys.Clock(d.duration)}";
                var cam = TimelineKeys.CameraAt(d, d.time);
                showing.text = cam != null ? $"Showing {cam.name}." : "No shot camera at this moment.";
            }
            ShowTime();
            card.schedule.Execute(ShowTime).Every(150);

            double frame = 1.0 / Math.Max(1.0, ((TimelineAsset)d.playableAsset).editorSettings.frameRate);
            var row = TfUi.Row(4);
            row.style.flexWrap = Wrap.Wrap;
            TfUi.Add(row,
                TfUi.Button("Start", "Moves the playhead to the start.", () => SetTime(d, 0), TfButtonStyle.Quiet),
                TfUi.Button("Back 1 s", "Moves the playhead back one second.", () => SetTime(d, d.time - 1), TfButtonStyle.Quiet),
                TfUi.Button("Back 1 frame", "Moves the playhead back one frame.", () => SetTime(d, d.time - frame), TfButtonStyle.Quiet),
                TfUi.Button("On 1 frame", "Moves the playhead on one frame.", () => SetTime(d, d.time + frame), TfButtonStyle.Quiet),
                TfUi.Button("On 1 s", "Moves the playhead on one second.", () => SetTime(d, d.time + 1), TfButtonStyle.Quiet),
                TfUi.Button("End", "Moves the playhead to the end.", () => SetTime(d, d.duration), TfButtonStyle.Quiet));
            card.Add(TfUi.Space(4));
            card.Add(row);
            var slider = new Slider("Scrub", 0f, (float)d.duration) { value = (float)d.time, tooltip = "Drag to move the playhead. Objects follow their keys as you drag." };
            slider.RegisterValueChangedCallback(e => SetTime(d, e.newValue));
            card.Add(slider);
            card.Add(TfUi.Hint("Moving the playhead here moves animated objects to where they are at that moment. For a preview that puts everything back afterwards, scrub in the Timeline window instead."));
            return card;
        }

        // ---------- keys ----------

        VisualElement KeysSection(PlayableDirector d)
        {
            var go = Selection.activeGameObject;
            var section = new TfSection("animate", "keys", TfKind.Motion, "Move things with keys",
                () => go == null ? "Select an object" : $"{go.name}: {TimelineKeys.KeyTimes(d, go).Count} keys", true);
            var body = section.Body;
            body.Add(TfUi.Hint("1. Move the playhead. 2. Put the selected object where it should be at that moment. 3. Key it. Between keys it travels on its own."));
            body.Add(TfUi.Space(4));
            var eases = Enum.GetValues(typeof(KeyEase)).Cast<KeyEase>().ToList();
            body.Add(TfUi.Choice("How it moves through new keys", TimelineKeys.Help(keyEase), eases.Select(TimelineKeys.Label).ToList(), eases.IndexOf(keyEase), i => { keyEase = eases[i]; RebuildPage(); }));
            body.Add(TfUi.Hint(TimelineKeys.Help(keyEase)));
            body.Add(TfUi.Space(6));
            if (go == null)
            {
                body.Add(TfUi.Notice("Select an object, a camera or a character to key it.", TfNotice.Info));
                return section;
            }
            if (go.GetComponent<PlayableDirector>() == d)
            {
                body.Add(TfUi.Notice("That is the timeline's own player. Select the object you want to move.", TfNotice.Info));
                return section;
            }
            var rig = go.GetComponentInParent<TerraForgeRig>();
            var row = TfUi.Row(6);
            row.style.flexWrap = Wrap.Wrap;
            row.Add(TfUi.Button("Key it here", "Keys where the selected object is, which way it faces, its size and (for a camera) its zoom, at the playhead. You can undo this.", () =>
            {
                string msg = TimelineKeys.KeyObject(d, go, keyEase);
                AfterTimelineChange(d, msg);
            }, TfButtonStyle.Primary, TfIcon.Motion));
            if (rig != null && rig.built)
                row.Add(TfUi.Button("Key the pose", "Keys every bone of this character's pose at the playhead. Pose it on the Characters page first. You can undo this.", () =>
                {
                    string msg = TimelineKeys.KeyPose(d, rig, keyEase);
                    AfterTimelineChange(d, msg);
                }, TfButtonStyle.Normal, TfIcon.Person));
            row.Add(TfUi.Button("Delete the keys here", "Takes away this object's keys at the playhead. You can undo this.", () =>
            {
                int n = TimelineKeys.DeleteKeys(d, go);
                AfterTimelineChange(d, n > 0 ? $"Took away {n} key values at {TimelineKeys.Clock(d.time)}." : $"{go.name} has no key at {TimelineKeys.Clock(d.time)}.");
            }, TfButtonStyle.Quiet, TfIcon.Cross));
            body.Add(row);

            var times = TimelineKeys.KeyTimes(d, go);
            if (times.Count > 0)
            {
                body.Add(TfUi.Space(6));
                body.Add(TfUi.Text("Keys (press one to go there)", TfUi.SmallSize, TfUi.Pal.text2, bold: true));
                var chips = new VisualElement { style = { flexDirection = FlexDirection.Row, flexWrap = Wrap.Wrap, marginTop = 2f } };
                foreach (var t in times.Take(40))
                {
                    var time = t;
                    var chip = TfUi.Button(TimelineKeys.Clock(time), "Moves the playhead to this key.", () => SetTime(d, time), Math.Abs(time - d.time) < 1e-3 ? TfButtonStyle.Primary : TfButtonStyle.Quiet);
                    TfUi.Margin(chip, 0, 4, 4, 0);
                    chips.Add(chip);
                }
                body.Add(chips);
                if (times.Count > 40) body.Add(TfUi.Hint($"And {times.Count - 40} more. The Timeline window shows them all."));
            }
            return section;
        }

        // ---------- character clips ----------

        VisualElement ClipsOnTimelineSection(PlayableDirector d)
        {
            var go = Selection.activeGameObject;
            var animator = go != null ? go.GetComponentInChildren<Animator>() : null;
            var section = new TfSection("animate", "clips", TfKind.Play, "Character clips", () => animator == null ? "Select a character" : animator.name);
            var body = section.Body;
            body.Add(TfUi.Hint("Line up clips like walk or wave for a character. A clip that starts before the last one ends fades into it."));
            body.Add(TfUi.Space(4));
            if (animator == null)
            {
                body.Add(TfUi.Notice("Select a character with an Animator. The Characters page gives a model a skeleton and starter clips.", TfNotice.Info,
                    TfUi.Button("Go to Characters", "Opens the Characters page.", () => GoTo(Page.Characters), TfButtonStyle.Quiet, TfIcon.Person)));
                return section;
            }
            body.Add(TfUi.Object<AnimationClip>("Clip", "The clip to add at the playhead.", clipToAdd, c => clipToAdd = c));
            body.Add(TfUi.Slider("Fade (seconds)", "How long a clip takes to fade into the one before it, when they touch.", 0f, 2f, clipFade, v => clipFade = v));
            var add = TfUi.Button("Add the clip here", "Adds the clip to this character's clip track at the playhead. You can undo this.", () =>
            {
                if (clipToAdd == null) { status = "Pick a clip first."; return; }
                AfterTimelineChange(d, TimelineKeys.AddCharacterClip(d, animator, clipToAdd, clipFade));
            }, TfButtonStyle.Primary, TfIcon.Play);
            add.style.alignSelf = Align.FlexStart;
            add.style.marginTop = 6f;
            body.Add(add);
            return section;
        }

        // ---------- cameras ----------

        VisualElement CamerasSection(PlayableDirector d)
        {
            var cams = TimelineKeys.ShotCameras(d);
            var section = new TfSection("animate", "cameras", TfKind.Look, "Cameras and cuts", () => cams.Count == 0 ? "No cameras yet" : $"{cams.Count} cameras");
            var body = section.Body;
            body.Add(TfUi.Hint("Line up the Scene view the way the shot should look, then add a camera there. Cut to a camera to switch to it at the playhead. Select a camera and key it to move it during its shot."));
            body.Add(TfUi.Space(4));
            var add = TfUi.Button("Add a camera from the Scene view", "Adds a camera where the Scene view looks from, keys it there, and cuts to it at the playhead. You can undo this.", () =>
            {
                var cam = TimelineKeys.AddCamera(d, keyEase);
                Selection.activeGameObject = cam.gameObject;
                AfterTimelineChange(d, $"Added {cam.name} and cut to it at {TimelineKeys.Clock(d.time)}.");
            }, TfButtonStyle.Primary, TfIcon.Focus);
            add.style.alignSelf = Align.FlexStart;
            body.Add(add);
            foreach (var cam in cams)
            {
                var c = cam;
                var row = TfUi.Row(6);
                row.style.marginTop = 6f;
                row.style.alignItems = Align.Center;
                var label = TfUi.Text(c.name, TfUi.BodySize, TfUi.Pal.text);
                label.style.flexGrow = 1;
                TfUi.Add(row, label,
                    TfUi.Button("Cut to it here", "This camera shows from the playhead until the next cut. You can undo this.", () => AfterTimelineChange(d, TimelineKeys.CutTo(d, c)), TfButtonStyle.Normal),
                    TfUi.Button("Select", "Selects this camera, so you can move and key it.", () => { Selection.activeGameObject = c.gameObject; EditorGUIUtility.PingObject(c.gameObject); }, TfButtonStyle.Quiet),
                    TfUi.Button("Look through it", "Moves the Scene view to where this camera looks from.", () =>
                    {
                        var view = SceneView.lastActiveSceneView;
                        if (view != null) view.AlignViewToObject(c.transform);
                    }, TfButtonStyle.Quiet));
                body.Add(row);
            }
            return section;
        }

        // ---------- weather ----------

        VisualElement WeatherKeysSection(PlayableDirector d)
        {
            bool hasWeather = TerraForgeFind.All<TerraForgeWeather>().Any();
            var section = new TfSection("animate", "weather", TfKind.World, "Sky and weather over time", () => hasWeather ? "Key the weather" : "No sky and weather yet");
            var body = section.Body;
            body.Add(TfUi.Hint("Set the time of day, clouds, fog, rain, snow and wind on the Sky and weather page, come back and key them. Move the playhead, change the weather, key again. The weather blends between keys."));
            body.Add(TfUi.Space(4));
            var row = TfUi.Row(6);
            TfUi.Add(row,
                TfUi.Button("Key the sky and weather here", "Keys every weather setting at the playhead. You can undo this.", () => AfterTimelineChange(d, TimelineKeys.KeyWeather(d, keyEase)),
                    hasWeather ? TfButtonStyle.Primary : TfButtonStyle.Normal, TfIcon.Sky),
                TfUi.Button("Go to Sky and weather", "Opens the Sky and weather page.", () => GoTo(Page.SkyAndWeather), TfButtonStyle.Quiet, TfIcon.Arrow));
            body.Add(row);
            return section;
        }

        // ---------- tracks ----------

        VisualElement TracksSection(PlayableDirector d)
        {
            var tracks = TimelineKeys.Tracks(d).ToList();
            var section = new TfSection("animate", "tracks", TfKind.Parts, "What is on this timeline", () => $"{tracks.Count} tracks");
            var body = section.Body;
            if (tracks.Count == 0)
            {
                body.Add(TfUi.Hint("Nothing yet. Keys, clips, cameras and weather each add a track here."));
                return section;
            }
            foreach (var (track, bound) in tracks)
            {
                var row = TfUi.Row(6);
                row.style.alignItems = Align.Center;
                row.style.marginTop = 4f;
                string kind = track is ActivationTrack ? "Shot" : track.name.EndsWith(" clips") ? "Clips" : track.name.EndsWith(" pose keys") ? "Pose keys" : track is AnimationTrack ? "Keys" : track.GetType().Name;
                var text = new VisualElement { style = { flexGrow = 1 } };
                text.Add(TfUi.Text(track.name, TfUi.BodySize, TfUi.Pal.text));
                text.Add(TfUi.Hint($"{kind}, {track.GetClips().Count()} clips{(bound == null ? ", not linked to anything in the scene" : "")}"));
                row.Add(text);
                var target = bound == null ? null : bound is Component comp ? comp.gameObject : bound as GameObject;
                if (target != null)
                    row.Add(TfUi.Button("Select", "Selects what this track moves.", () => { Selection.activeGameObject = target; EditorGUIUtility.PingObject(target); }, TfButtonStyle.Quiet));
                body.Add(row);
            }
            return section;
        }

        // ---------- render out ----------

        VisualElement RenderSection()
        {
            bool installed = RecorderInstalled;
            var section = new TfSection("animate", "render", TfKind.Files, "Make a video", () => installed ? "With Unity Recorder" : "Needs Unity Recorder");
            var body = section.Body;
            body.Add(TfUi.Hint("Unity Recorder plays the timeline and saves a video or a picture for each frame, like TerraForge's Render out."));
            body.Add(TfUi.Space(4));
            if (!installed)
            {
                var add = TfUi.Button("Add Unity Recorder", "Adds Unity's Recorder package to this project through the Package Manager.", () =>
                {
                    UnityEditor.PackageManager.Client.Add(RecorderPackage);
                    status = "Adding Unity Recorder. Unity reloads when it is in.";
                }, TfButtonStyle.Primary, TfIcon.Parts);
                add.style.alignSelf = Align.FlexStart;
                body.Add(add);
                return section;
            }
            var open = TfUi.Button("Open the Recorder window", "Opens Unity Recorder. Add a Movie recorder, then press Start Recording.", () =>
            {
                if (!EditorApplication.ExecuteMenuItem("Window/General/Recorder/Recorder Window")) status = "The Recorder window is under Window > General > Recorder.";
            }, TfButtonStyle.Primary, TfIcon.Picture);
            open.style.alignSelf = Align.FlexStart;
            body.Add(open);
            body.Add(TfUi.Hint("In the Recorder window, add a Movie recorder, set Recording Mode to Time Interval from 0 to the timeline's length, then press Start Recording. It plays the scene in Play mode while it records."));
            return section;
        }
    }
}
