using System;
using System.Collections.Generic;
using System.Linq;
using UnityEditor;
using UnityEngine;
using UnityEngine.UIElements;

namespace TerraForge.EditorTools
{
    /// <summary>
    /// The Characters page: give a model a skeleton (guess the joints, move the dots, make the bones
    /// with skin weights), pose it with ready-made poses or by dragging hands and feet, make it
    /// Humanoid, make and preview starter clips, and add Animation Rigging controls for Play mode.
    /// </summary>
    public partial class TerraForgeWindow
    {
        const string RiggingPackage = "com.unity.animation.rigging";
        static bool RiggingInstalled => Type.GetType("UnityEngine.Animations.Rigging.RigBuilder, Unity.Animation.Rigging") != null;

        RigBody newBody = RigBody.TwoLegs;
        bool showDotNames;
        bool dragLimbs;
        AnimationClip previewClip;
        bool previewing;
        double previewStart;

        static GameObject SelectedCharacterObject()
        {
            var go = Selection.activeGameObject;
            if (go == null) return null;
            var rig = go.GetComponentInParent<TerraForgeRig>();
            return rig != null ? rig.gameObject : go;
        }

        string CharactersSignature()
        {
            var go = SelectedCharacterObject();
            if (go == null) return "none|" + RiggingInstalled;
            var rig = go.GetComponent<TerraForgeRig>();
            var animator = go.GetComponentInChildren<Animator>();
            return string.Join("|", go.GetHashCode(), rig != null, rig != null && rig.built, rig != null ? rig.plan.Count : -1, rig != null ? (int)rig.body : -1,
                SkeletonMaker.HasBones(go), animator != null && animator.isHuman, RiggingInstalled);
        }

        VisualElement CharactersPage()
        {
            var p = TfUi.Pal;
            var page = new VisualElement();
            var go = SelectedCharacterObject();
            var rig = go != null ? go.GetComponent<TerraForgeRig>() : null;

            SceneView.duringSceneGui -= OnCharactersScene;
            SceneView.duringSceneGui += OnCharactersScene;
            page.RegisterCallback<DetachFromPanelEvent>(_ => SceneView.duringSceneGui -= OnCharactersScene);

            var top = TfUi.Card();
            top.Add(TfUi.Text("Your character", TfUi.HeadingSize, p.text, bold: true));
            page.Add(top);
            page.Add(TfUi.Space(6));

            if (go == null)
            {
                top.Add(TfUi.Hint("Select a model in the Scene view or the Hierarchy. A model with no skeleton gets one here; a model that already has bones can be posed straight away."));
                top.Add(TfUi.Space(4));
                top.Add(TfUi.Notice("Nothing is selected.", TfNotice.Info));
                return page;
            }

            bool hasBones = SkeletonMaker.HasBones(go);
            if (rig != null && rig.built)
            {
                top.Add(TfUi.Text(go.name, TfUi.BodySize, p.text, bold: true));
                top.Add(TfUi.Hint($"{RigFit.Label(rig.body)}, {rig.bones.Count(b => b != null)} bones."));
                page.Add(PoseSection(rig));
                page.Add(HumanoidSection(rig));
                page.Add(ClipsSection(rig));
                page.Add(ControlsSection(rig));
                if (rig.sourceMesh != null && go.GetComponent<SkinnedMeshRenderer>() != null)
                    page.Add(RebuildSkeletonSection(rig));
                return page;
            }
            if (hasBones && (rig == null || rig.plan.Count == 0))
            {
                top.Add(TfUi.Text(go.name, TfUi.BodySize, p.text, bold: true));
                top.Add(TfUi.Notice("This model already has a skeleton. Use it as a character to pose it, make clips and make it Humanoid.", TfNotice.Good,
                    TfUi.Button("Use as a character", "Finds its bones and keeps their pose now as the rest pose. You can undo this.", () =>
                    {
                        var adopted = SkeletonMaker.Adopt(go);
                        status = $"{go.name} is ready to pose: {RigFit.Label(adopted.body).ToLowerInvariant()}, {adopted.bones.Count} bones.";
                        RebuildPage();
                    }, TfButtonStyle.Primary, TfIcon.Person)));
                return page;
            }

            var (holder, mesh, parts) = rig != null ? (rig.gameObject, rig.sourceMesh, 1) : SkeletonMaker.FindMesh(go);
            if (mesh == null)
            {
                top.Add(TfUi.Notice(parts > 1
                    ? $"{go.name} has {parts} mesh parts. Select the one part to give a skeleton, or join them into one mesh first."
                    : $"{go.name} has no mesh to give a skeleton. Select a model or a shape.", TfNotice.Info));
                return page;
            }
            top.Add(TfUi.Text(holder.name, TfUi.BodySize, p.text, bold: true));
            top.Add(TfUi.Hint(rig == null ? "No skeleton yet. Pick the kind of body below, then guess the joints." : "Move the dots in the Scene view onto the joints, then make the skeleton."));
            page.Add(SkeletonSection(holder, mesh, rig));
            return page;
        }

        // ---------- giving it a skeleton ----------

        VisualElement SkeletonSection(GameObject holder, Mesh mesh, TerraForgeRig rig)
        {
            var section = new TfSection("characters", "skeleton", TfKind.Parts, "Give it a skeleton",
                () => rig == null ? "Step 1: pick the body" : $"Step 2: {rig.plan.Count} dots to place", true);
            var body = section.Body;
            if (rig != null) newBody = rig.body;

            body.Add(TfUi.Text("1. What kind of body is it?", TfUi.BodySize, TfUi.Pal.text, bold: true));
            var tiles = new VisualElement { style = { flexDirection = FlexDirection.Row, flexWrap = Wrap.Wrap, marginTop = 4f } };
            var icons = new[] { TfIcon.Person, TfIcon.Diamond, TfIcon.Links, TfIcon.Cube };
            foreach (RigBody kind in Enum.GetValues(typeof(RigBody)))
            {
                var k = kind;
                var b = TfUi.Button(RigFit.Label(k), RigFit.Help(k), () =>
                {
                    newBody = k;
                    if (rig != null)
                    {
                        Undo.RecordObject(rig, "Change body");
                        rig.body = k;
                        RigFit.Fit(rig, rig.sourceMesh);
                        SceneView.RepaintAll();
                        status = $"Guessed the joints again for {RigFit.Label(k).ToLowerInvariant()}.";
                    }
                    RebuildPage();
                }, newBody == k ? TfButtonStyle.Primary : TfButtonStyle.Normal, icons[(int)k]);
                b.style.width = new Length(46, LengthUnit.Percent);
                b.style.flexGrow = 1;
                TfUi.Margin(b, 0, 6, 6, 0);
                tiles.Add(b);
            }
            body.Add(tiles);
            body.Add(TfUi.Hint(RigFit.Help(newBody)));
            if (newBody == RigBody.Chain)
            {
                int bones = rig != null ? rig.chainBones : EditorPrefs.GetInt("TerraForge.ChainBones", 8);
                body.Add(TfUi.SliderInt("Bones in the chain", "More bones bend more smoothly.", 2, 32, bones, v =>
                {
                    EditorPrefs.SetInt("TerraForge.ChainBones", v);
                    if (rig == null) return;
                    Undo.RecordObject(rig, "Change chain");
                    rig.chainBones = v;
                    RigFit.Fit(rig, rig.sourceMesh);
                    SceneView.RepaintAll();
                }));
            }

            body.Add(TfUi.Space(6));
            body.Add(TfUi.Text("2. Guess where the joints are", TfUi.BodySize, TfUi.Pal.text, bold: true));
            body.Add(TfUi.Hint("TerraForge looks at the model's shape and puts a dot on each joint. Nothing changes on the model yet."));
            var guess = TfUi.Button(rig == null ? "Guess the joints" : "Guess again", "Places the joint dots from the model's shape. You can undo this.", () =>
            {
                if (!mesh.isReadable) { status = $"Unity can't read the mesh {mesh.name}. Tick Read/Write in its model's import settings, then try again."; return; }
                var r = holder.GetComponent<TerraForgeRig>();
                if (r == null) r = Undo.AddComponent<TerraForgeRig>(holder);
                Undo.RecordObject(r, "Guess the joints");
                r.body = newBody;
                r.chainBones = EditorPrefs.GetInt("TerraForge.ChainBones", 8);
                r.sourceMesh = mesh;
                r.built = false;
                RigFit.Fit(r, mesh);
                EditorUtility.SetDirty(r);
                Selection.activeGameObject = holder;
                SceneView.lastActiveSceneView?.FrameSelected();
                SceneView.RepaintAll();
                status = $"Placed {r.plan.Count} joint dots. Drag them in the Scene view if any are off.";
                RebuildPage();
            }, rig == null ? TfButtonStyle.Primary : TfButtonStyle.Normal, TfIcon.Sparkle);
            guess.style.alignSelf = Align.FlexStart;
            guess.style.marginTop = 4f;
            body.Add(guess);
            if (rig == null) return section;

            body.Add(TfUi.Space(6));
            body.Add(TfUi.Text("3. Move any dot that is off", TfUi.BodySize, TfUi.Pal.text, bold: true));
            body.Add(TfUi.Hint("Drag the dots in the Scene view. Each should sit inside the model where the joint bends. Dots are blue on the character's left, orange on its right."));
            body.Add(TfUi.Toggle("Move both sides together", "Moving a dot on one side moves the matching dot on the other side, and middle dots stay on the middle line.", rig.mirror, v =>
            {
                Undo.RecordObject(rig, "Mirror dots");
                rig.mirror = v;
            }));
            body.Add(TfUi.Toggle("Show dot names", "Writes each dot's name next to it in the Scene view.", showDotNames, v => { showDotNames = v; SceneView.RepaintAll(); }));
            if (rig.body == RigBody.Chain)
            {
                var swap = TfUi.Button("Swap the ends", "Makes the other end of the chain its start (the end that stays put).", () =>
                {
                    Undo.RecordObject(rig, "Swap chain ends");
                    RigFit.SwapChainEnds(rig);
                    SceneView.RepaintAll();
                }, TfButtonStyle.Quiet, TfIcon.Arrow);
                swap.style.alignSelf = Align.FlexStart;
                body.Add(swap);
            }

            body.Add(TfUi.Space(6));
            body.Add(TfUi.Text("4. Make the skeleton", TfUi.BodySize, TfUi.Pal.text, bold: true));
            body.Add(TfUi.Slider("Bend softness", "How softly the skin bends at the joints. Low is sharp, like a robot; high is soft, like cloth.", 0f, 1f, rig.softness, v =>
            {
                Undo.RecordObject(rig, "Bend softness");
                rig.softness = v;
            }));
            var row = TfUi.Row();
            TfUi.Add(row,
                TfUi.Button("Make the skeleton", "Adds a bone at each dot and makes the skin follow the bones. You can undo this.", () =>
                {
                    status = SkeletonMaker.Build(rig);
                    RebuildPage();
                }, TfButtonStyle.Primary, TfIcon.Tick),
                TfUi.Button("Start over", "Removes the dots and the character settings from this model.", () =>
                {
                    Undo.DestroyObjectImmediate(rig);
                    status = "Removed the joint dots.";
                    RebuildPage();
                }, TfButtonStyle.Quiet, TfIcon.Cross));
            body.Add(row);
            return section;
        }

        VisualElement RebuildSkeletonSection(TerraForgeRig rig)
        {
            var section = new TfSection("characters", "remake", TfKind.More, "Change the skeleton", () => "Take it off to move the dots");
            section.Body.Add(TfUi.Hint("To move a joint, take the skeleton off, move the dots, and make it again. Poses and clips made for the old skeleton may need making again."));
            var b = TfUi.Button("Take the skeleton off", "Puts the plain mesh back and keeps the dots. You can undo this.", () =>
            {
                status = SkeletonMaker.Remove(rig);
                RebuildPage();
            }, TfButtonStyle.Quiet, TfIcon.Cross);
            b.style.alignSelf = Align.FlexStart;
            section.Body.Add(b);
            return section;
        }

        // ---------- posing ----------

        VisualElement PoseSection(TerraForgeRig rig)
        {
            var section = new TfSection("characters", "pose", TfKind.Motion, "Pose", () => dragLimbs ? "Dragging hands and feet" : "Ready-made poses", true);
            var body = section.Body;
            body.Add(TfUi.Text("Ready-made poses", TfUi.BodySize, TfUi.Pal.text, bold: true));
            var tiles = new VisualElement { style = { flexDirection = FlexDirection.Row, flexWrap = Wrap.Wrap, marginTop = 4f } };
            foreach (var recipe in Poses.For(rig.body))
            {
                var r = recipe;
                var b = TfUi.Button(r.name, r.help + " Starts from the rest pose. You can undo this.", () =>
                {
                    Poses.Apply(rig, r);
                    status = $"Posed {rig.name}: {r.name.ToLowerInvariant()}.";
                }, TfButtonStyle.Normal, TfIcon.Person);
                b.style.width = new Length(30, LengthUnit.Percent);
                b.style.flexGrow = 1;
                TfUi.Margin(b, 0, 6, 6, 0);
                tiles.Add(b);
            }
            body.Add(tiles);

            body.Add(TfUi.Space(4));
            body.Add(TfUi.Toggle("Drag hands and feet", "Shows a handle on each hand and foot in the Scene view. Drag one and the arm or leg bends to follow.", dragLimbs, v =>
            {
                dragLimbs = v;
                SceneView.RepaintAll();
                section.Refresh();
            }));
            body.Add(TfUi.Hint("To turn one bone, pick it here, then drag Unity's turn handles in the Scene view."));
            var names = rig.boneNames.Where((n, i) => rig.bones[i] != null).ToList();
            var bonesLive = rig.bones.Where(t => t != null).ToList();
            if (names.Count > 0)
                body.Add(TfUi.Choice("Pick a bone", "Selects the bone and switches to the Turn tool (E).", names.Prepend("Choose…").ToList(), 0, i =>
                {
                    if (i == 0) return;
                    Selection.activeTransform = bonesLive[i - 1];
                    Tools.current = Tool.Rotate;
                }));

            var row = TfUi.Row();
            TfUi.Add(row,
                TfUi.Button("Back to rest", "Puts every bone back in the rest pose. You can undo this.", () =>
                {
                    Poses.RecordBones(rig, "Back to rest pose");
                    Poses.Rest(rig);
                    status = "Back in the rest pose.";
                }, TfButtonStyle.Normal, TfIcon.Home),
                TfUi.Button("Left to right", "Copies the pose of the left arm and leg onto the right side.", () => { Poses.CopySide(rig, true); status = "Copied the left side's pose to the right."; }, TfButtonStyle.Quiet),
                TfUi.Button("Right to left", "Copies the pose of the right arm and leg onto the left side.", () => { Poses.CopySide(rig, false); status = "Copied the right side's pose to the left."; }, TfButtonStyle.Quiet));
            body.Add(row);
            var keep = TfUi.Button("Keep this as the rest pose", "The pose now becomes the one that Back to rest and ready-made poses start from.", () =>
            {
                Undo.RecordObject(rig, "Keep rest pose");
                rig.StoreRest();
                status = "Kept this pose as the rest pose.";
            }, TfButtonStyle.Quiet);
            keep.style.alignSelf = Align.FlexStart;
            keep.style.marginTop = 4f;
            body.Add(keep);
            return section;
        }

        // ---------- Humanoid ----------

        VisualElement HumanoidSection(TerraForgeRig rig)
        {
            var animator = rig.GetComponentInChildren<Animator>();
            bool human = animator != null && animator.isHuman;
            var importer = SkeletonMaker.ImporterOf(rig.gameObject);
            var section = new TfSection("characters", "humanoid", TfKind.Links, "Humanoid", () => human ? "Humanoid" : "Not Humanoid yet");
            var body = section.Body;
            body.Add(TfUi.Hint("Humanoid characters share clips: a walk made for one, or one from Mixamo, plays on any other. This matches TerraForge's clip retargeting."));
            if (human)
            {
                body.Add(TfUi.Notice($"{rig.name} is Humanoid.", TfNotice.Good));
                return section;
            }
            if (rig.body != RigBody.TwoLegs)
            {
                body.Add(TfUi.Notice("Only two-legged characters can be Humanoid. Clips for this character turn its bones directly.", TfNotice.Info));
                return section;
            }
            if (importer != null)
            {
                body.Add(TfUi.Notice($"This model comes from {System.IO.Path.GetFileName(importer.assetPath)}. Unity can match its bones to the Humanoid ones.", TfNotice.Info,
                    TfUi.Button("Make it Humanoid", "Sets the model file's Rig to Humanoid and reimports it.", () =>
                    {
                        status = SkeletonMaker.MakeImportedHumanoid(importer);
                        RebuildPage();
                    }, TfButtonStyle.Primary)));
                return section;
            }
            if (rig.plan.Count > 0)
            {
                body.Add(TfUi.Notice("This skeleton was made here, so its bones already have Humanoid names.", TfNotice.Info,
                    TfUi.Button("Make it Humanoid", "Makes a Humanoid avatar for this skeleton and adds an Animator that uses it.", () =>
                    {
                        status = SkeletonMaker.MakeBuiltHumanoid(rig);
                        RebuildPage();
                    }, TfButtonStyle.Primary)));
                return section;
            }
            body.Add(TfUi.Notice("Give this character an Animator with a Humanoid avatar in the Inspector, or bring it in as an FBX file.", TfNotice.Info));
            return section;
        }

        // ---------- clips ----------

        VisualElement ClipsSection(TerraForgeRig rig)
        {
            var animator = rig.GetComponentInChildren<Animator>();
            var section = new TfSection("characters", "clips", TfKind.Play, "Clips", () => previewing && previewClip != null ? "Playing " + previewClip.name : "Starter clips and preview");
            var body = section.Body;
            body.Add(TfUi.Hint("Starter clips: " + string.Join(", ", Poses.StarterNames(rig)) + "."));
            var make = TfUi.Button("Make the starter clips", "Makes TerraForge's starter clips for this character in Assets/TerraForge/Characters.", () =>
            {
                StopPreview();
                var clips = Poses.MakeStarterClips(rig, animator);
                if (clips.Count > 0) previewClip = clips[0];
                bool human = animator != null && animator.isHuman;
                status = $"Made {clips.Count} clips{(human ? " as Humanoid clips" : "")}. Preview one below.";
                RebuildPage();
            }, TfButtonStyle.Primary, TfIcon.Sparkle);
            make.style.alignSelf = Align.FlexStart;
            make.style.marginTop = 4f;
            body.Add(make);

            body.Add(TfUi.Space(6));
            body.Add(TfUi.Object<AnimationClip>("Clip", "Any Animation Clip for this character, from the starter clips, Mixamo or elsewhere.", previewClip, c => { StopPreview(); previewClip = c; RebuildPage(); }));
            var row = TfUi.Row();
            TfUi.Add(row,
                TfUi.Button(previewing ? "Stop" : "Preview", "Plays the clip on the character in the Scene view, without entering Play mode.", () =>
                {
                    if (previewing) StopPreview(); else StartPreview(rig);
                    RebuildPage();
                }, previewing ? TfButtonStyle.Normal : TfButtonStyle.Primary, previewing ? TfIcon.Cross : TfIcon.Play),
                TfUi.Button("Play it in Play mode", "Gives the character an Animator that plays this clip on a loop when you press Play.", () =>
                {
                    if (previewClip == null) { status = "Pick a clip first."; return; }
                    var a = rig.GetComponentInChildren<Animator>();
                    if (a == null) a = Undo.AddComponent<Animator>(rig.gameObject);
                    Undo.RecordObject(a, "Play clip");
                    a.runtimeAnimatorController = Poses.ControllerFor(previewClip);
                    status = $"{rig.name} plays {previewClip.name} when you press Play.";
                }, TfButtonStyle.Normal, TfIcon.Play));
            body.Add(row);
            if (previewClip != null && previewClip.humanMotion && (animator == null || !animator.isHuman))
                body.Add(TfUi.Notice("This is a Humanoid clip. It plays only on a Humanoid character.", TfNotice.Warning));
            body.Add(TfUi.Hint("To key your own clips, use the Animate page, or Unity's Animation window (Window > Animation > Animation)."));
            return section;
        }

        void StartPreview(TerraForgeRig rig)
        {
            if (previewClip == null) { status = "Pick a clip first."; return; }
            if (!AnimationMode.InAnimationMode()) AnimationMode.StartAnimationMode();
            previewing = true;
            previewStart = EditorApplication.timeSinceStartup;
            var target = rig.GetComponentInChildren<Animator>() != null ? rig.GetComponentInChildren<Animator>().gameObject : rig.gameObject;
            EditorApplication.CallbackFunction tick = null;
            tick = () =>
            {
                if (this == null || page != Page.Characters) { EditorApplication.update -= tick; StopPreview(); return; }
                if (!previewing || previewClip == null || target == null) { EditorApplication.update -= tick; return; }
                float t = (float)(EditorApplication.timeSinceStartup - previewStart);
                if (previewClip.length > 0f) t %= previewClip.length;
                AnimationMode.BeginSampling();
                AnimationMode.SampleAnimationClip(target, previewClip, t);
                AnimationMode.EndSampling();
                SceneView.RepaintAll();
            };
            EditorApplication.update += tick;
        }

        void StopPreview()
        {
            previewing = false;
            if (AnimationMode.InAnimationMode()) AnimationMode.StopAnimationMode();
        }

        // ---------- Animation Rigging ----------

        VisualElement ControlsSection(TerraForgeRig rig)
        {
            bool installed = RiggingInstalled;
            var section = new TfSection("characters", "controls", TfKind.Links, "Hand and foot controls for Play mode", () => installed ? "With Animation Rigging" : "Needs Animation Rigging");
            var body = section.Body;
            body.Add(TfUi.Hint("Unity's Animation Rigging package adds targets that hands and feet reach for while the game runs and in Timeline, like TerraForge's pinned hands and feet."));
            if (!installed)
            {
                var add = TfUi.Button("Add Animation Rigging", "Adds Unity's Animation Rigging package to this project through the Package Manager.", () =>
                {
                    UnityEditor.PackageManager.Client.Add(RiggingPackage);
                    status = "Adding Animation Rigging. Unity reloads when it is in.";
                }, TfButtonStyle.Primary, TfIcon.Parts);
                add.style.alignSelf = Align.FlexStart;
                add.style.marginTop = 6f;
                body.Add(add);
                return section;
            }
            var b = TfUi.Button("Add hand and foot controls", "Adds a target for each hand and foot, with the bend direction, under a Controls object. You can undo this.", () =>
            {
                status = RiggingControls.Add(rig);
                RebuildPage();
            }, TfButtonStyle.Primary, TfIcon.Person);
            b.style.alignSelf = Align.FlexStart;
            b.style.marginTop = 6f;
            body.Add(b);
            return section;
        }

        // ---------- the Scene view ----------

        void OnCharactersScene(SceneView view)
        {
            if (this.page != Page.Characters) return;
            var go = SelectedCharacterObject();
            var rig = go != null ? go.GetComponent<TerraForgeRig>() : null;
            if (rig == null) return;
            if (!rig.built && rig.plan.Count > 0) DrawDots(rig);
            else if (rig.built && dragLimbs) DrawReachers(rig);
        }

        static readonly Color LeftColour = new Color(0.35f, 0.65f, 1f);
        static readonly Color RightColour = new Color(1f, 0.6f, 0.3f);

        void DrawDots(TerraForgeRig rig)
        {
            var tr = rig.transform;
            Color ColourOf(RigSide s) => s == RigSide.Left ? LeftColour : s == RigSide.Right ? RightColour : Color.white;
            using (new Handles.DrawingScope())
            {
                Handles.zTest = UnityEngine.Rendering.CompareFunction.Always;
                for (int i = 0; i < rig.plan.Count; i++)
                {
                    Handles.color = ColourOf(rig.plan[i].side);
                    Handles.DrawLine(tr.TransformPoint(rig.plan[i].head), tr.TransformPoint(rig.TipOf(i)), 2f);
                }
                for (int i = 0; i < rig.plan.Count; i++)
                {
                    var b = rig.plan[i];
                    Dot(rig, i, false, b.head, ColourOf(b.side), b.label);
                    if (b.tipChild < 0) Dot(rig, i, true, b.tip, ColourOf(b.side), b.label + " end");
                }
            }
        }

        void Dot(TerraForgeRig rig, int bone, bool tip, Vector3 local, Color colour, string label)
        {
            var world = rig.transform.TransformPoint(local);
            float size = HandleUtility.GetHandleSize(world) * 0.07f;
            Handles.color = colour;
            EditorGUI.BeginChangeCheck();
            var moved = Handles.FreeMoveHandle(world, size, Vector3.zero, Handles.SphereHandleCap);
            if (EditorGUI.EndChangeCheck())
            {
                Undo.RecordObject(rig, "Move joint dot");
                RigFit.SetDot(rig, bone, tip, rig.transform.InverseTransformPoint(moved));
                EditorUtility.SetDirty(rig);
            }
            if (showDotNames) Handles.Label(world + Vector3.up * size * 1.5f, label, EditorStyles.miniBoldLabel);
        }

        void DrawReachers(TerraForgeRig rig)
        {
            foreach (var (label, bone) in Poses.Reachers(rig))
            {
                var pos = bone.position;
                float size = HandleUtility.GetHandleSize(pos) * 0.1f;
                Handles.color = label.StartsWith("Left") ? LeftColour : RightColour;
                EditorGUI.BeginChangeCheck();
                var moved = Handles.FreeMoveHandle(pos, size, Vector3.zero, Handles.SphereHandleCap);
                if (EditorGUI.EndChangeCheck())
                {
                    Undo.RecordObjects(new UnityEngine.Object[] { bone.parent, bone.parent.parent }, "Reach with " + label.ToLowerInvariant());
                    Poses.Reach(bone, moved);
                }
                Handles.Label(pos + Vector3.up * size * 1.6f, label, EditorStyles.miniBoldLabel);
            }
        }
    }
}
