using System;
using System.Collections.Generic;
using System.Linq;
using UnityEditor;
using UnityEngine;
using UnityEngine.UIElements;

namespace TerraForge.EditorTools
{
    /// <summary>
    /// The frame of the TerraForge window, built with UI Toolkit in TerraForge's calm style:
    /// a top bar (Glossary, Keyboard shortcuts, Focus mode), the page list on the left grouped like
    /// the app's modes (it never moves), and on the right the page's title, a one-line guide, its
    /// step-by-step tutorial (folded away once you know it) and the page itself. The status bar at
    /// the bottom keeps the last thing that happened, with the Notices list beside it.
    /// Keys, when the window has focus: F1 Glossary, Ctrl+/ (Cmd+/ on a Mac) Keyboard shortcuts,
    /// F11 Focus mode, Esc stops a brush.
    /// </summary>
    public partial class TerraForgeWindow
    {
        // The pages, in the order of the list on the left. Kept by name in EditorPrefs.
        enum Page { Start, Scene, Library, Pictures, Ground, Water, Model, ModelPaint, Materials, Characters, Animate, Objects, Plants, GroundPaint, SkyAndWeather, Look, Effects, Sound, Glossary, Keys, Settings }

        struct PageInfo
        {
            public Page page;
            public string group;     // shown above the first page of a group (the app's mode)
            public string label;     // the list entry, and the page title
            public TfIcon icon;
            public TfKind kind;      // the colour of the page's icon
            public string tip;
            public string guide;     // one line under the title
            public string tutorial;  // the "## " heading in Documentation~/Tutorials.md, or null
        }

        static readonly PageInfo[] Pages =
        {
            new PageInfo { page = Page.Start, group = "Get started", label = "Start here", icon = TfIcon.Home, kind = TfKind.Start,
                tip = "Checks this project is ready for TerraForge, and points you to each job.",
                guide = "Fix anything marked with a cross, then pick what you want to do.",
                tutorial = "Start here" },
            new PageInfo { page = Page.Scene, group = "Scene", label = "Import and save", icon = TfIcon.Import, kind = TfKind.Files,
                tip = "Bring a TerraForge export into Unity, save your Unity changes back, and bring in timelines.",
                guide = "Pick the TerraForge export folder, check what it will make, then import.",
                tutorial = "Bring a TerraForge scene into Unity" },
            new PageInfo { page = Page.Library, label = "Library models", icon = TfIcon.Books, kind = TfKind.Parts,
                tip = "Models sent from TerraForge's Library, made into prefabs with detail levels (LOD Group).",
                guide = "In TerraForge, use Prepare models > Send to Unity. The prefabs are made here by themselves.",
                tutorial = "Bring in Library models" },
            new PageInfo { page = Page.Pictures, label = "Pictures", icon = TfIcon.Picture, kind = TfKind.Look,
                tip = "Sprites from TerraForge's Render images tool.",
                guide = "Copy the folder TerraForge saved into Assets. The sprites set themselves up.",
                tutorial = "Bring in pictures and sprite sheets" },
            new PageInfo { page = Page.Ground, group = "Terrain", label = "Ground shape", icon = TfIcon.Terrain, kind = TfKind.Shape,
                tip = "Raise, lower, smooth, flatten and erode the ground, build ramps, and make new ground.",
                guide = "Pick a brush, then click or drag on the ground. Shift does the opposite. Esc stops the brush.",
                tutorial = "Shape the ground" },
            new PageInfo { page = Page.Water, label = "Lakes and rivers", icon = TfIcon.World, kind = TfKind.World,
                tip = "Lakes and rivers from TerraForge's water.json.",
                guide = "Pick the water.json TerraForge exported, add it, then change each lake or river.",
                tutorial = "Add lakes and rivers" },
            new PageInfo { page = Page.Model, group = "Model", label = "Shapes and models", icon = TfIcon.Cube, kind = TfKind.Shape,
                tip = "Add TerraForge's starting shapes, bring in glTF, FBX and OBJ models, move them, and find everything in the scene.",
                guide = "Add a shape or bring in a model, then move, turn or resize it with the handles.",
                tutorial = "Add shapes and models" },
            new PageInfo { page = Page.ModelPaint, label = "Paint on models", icon = TfIcon.Brush, kind = TfKind.Look,
                tip = "Paint colour, roughness, metal, bumps and glow onto a model in layers, with smart materials, and save a texture set for Unity's Lit material.",
                guide = "Select a model and start painting, then drag on it in the Scene view. Save writes the textures.",
                tutorial = "Paint textures on a model" },
            new PageInfo { page = Page.Materials, group = "Materials", label = "Materials", icon = TfIcon.Sphere, kind = TfKind.Look,
                tip = "Make materials from TerraForge's presets, change their colour, roughness, metal and glow, and put them on objects.",
                guide = "Pick a preset to make a material, change it, then select objects and press Use on the selection.",
                tutorial = "Make and use materials" },
            new PageInfo { page = Page.Characters, group = "Characters", label = "Characters", icon = TfIcon.Person, kind = TfKind.Motion,
                tip = "Give a model a skeleton, pose it, make it Humanoid, and make and preview starter clips.",
                guide = "Select a model, pick its kind of body, guess the joints, move any dot that is off, then make the skeleton.",
                tutorial = "Give a character a skeleton" },
            new PageInfo { page = Page.Animate, group = "Animate", label = "Animate", icon = TfIcon.Play, kind = TfKind.Play,
                tip = "Make timelines: key where things are, key poses, line up character clips, add cameras and cuts, and change the weather over time.",
                guide = "Make a timeline, move the playhead, put the selected object where it should be, then press Key. Repeat at another moment.",
                tutorial = "Animate with the timeline" },
            new PageInfo { page = Page.Objects, group = "Paint and Scatter", label = "Objects", icon = TfIcon.Tree, kind = TfKind.Amount,
                tip = "Spread or remove objects (trees, rocks) with a brush in the Scene view.",
                guide = "Pick an object, then click or drag on the ground. Shift + drag removes. Esc stops the brush.",
                tutorial = "Spread objects with a brush" },
            new PageInfo { page = Page.Plants, label = "Plants", icon = TfIcon.Grass, kind = TfKind.Amount,
                tip = "Paint grass and small plants on or off with a brush in the Scene view.",
                guide = "Pick a plant, then drag on the ground. Shift + drag thins plants out. Esc stops the brush.",
                tutorial = "Paint grass and plants" },
            new PageInfo { page = Page.GroundPaint, label = "Ground paint", icon = TfIcon.Brush, kind = TfKind.Look,
                tip = "Paint the ground's colour layers (grass, dirt, rock) with a brush.",
                guide = "Pick what the brush does and a layer, then drag on the ground. Shift + drag does the opposite. Esc stops the brush.",
                tutorial = "Paint the ground" },
            new PageInfo { page = Page.SkyAndWeather, group = "Sky and Weather", label = "Sky and weather", icon = TfIcon.Sky, kind = TfKind.World,
                tip = "Time of day, clouds, fog, rain, snow and wind, as in TerraForge.",
                guide = "Pick a preset first, then change single settings if you like.",
                tutorial = "Change the sky and weather" },
            new PageInfo { page = Page.Look, label = "Painted look", icon = TfIcon.Look, kind = TfKind.Look,
                tip = "Ink on paper, Soft toon, Watercolour and TerraForge's other painted looks.",
                guide = "Add a look to the scene, then pick one of TerraForge's looks or load look.json.",
                tutorial = "Give the scene a painted look" },
            new PageInfo { page = Page.Effects, group = "Effects", label = "Particle effects", icon = TfIcon.Sparkle, kind = TfKind.Motion,
                tip = "Make TerraForge's ready-made effects, bring in effects from the app, and change them: how many, colour, size, forces, shape, trails and bouncing.",
                guide = "Pick a ready-made effect, or select one in the scene, then change it part by part and press Play to see it.",
                tutorial = "Make a particle effect" },
            new PageInfo { page = Page.Sound, group = "Sound", label = "Sound", icon = TfIcon.Speaker, kind = TfKind.Play,
                tip = "Placed sounds and the weather's sound (rain, wind, water, birds, insects) from TerraForge's sound.json.",
                guide = "Pick the folder TerraForge's Export sound for Unity made, check what it will make, then import.",
                tutorial = "Bring in sound" },
            new PageInfo { page = Page.Glossary, group = "Help", label = "Glossary", icon = TfIcon.Glossary, kind = TfKind.More,
                tip = "Key words in plain language (F1).",
                guide = "Type a word to find it. The same words as TerraForge's own Glossary, plus a few Unity ones.",
                tutorial = null },
            new PageInfo { page = Page.Keys, label = "Keyboard shortcuts", icon = TfIcon.Keys, kind = TfKind.More,
                tip = "Every key this window and the Scene view use (Ctrl+/).",
                guide = "Keys work when the TerraForge window or the Scene view has focus, as listed.",
                tutorial = null },
            new PageInfo { page = Page.Settings, label = "Settings", icon = TfIcon.Gear, kind = TfKind.More,
                tip = "Colours, reduce motion and other settings for this window.",
                guide = "Settings are kept for every Unity project on this computer.",
                tutorial = "Settings" },
        };

        // ---------- state kept between redraws ----------

        Page page;
        bool moreSettings;
        DefaultAsset folderAsset;
        string folderOutside = "";
        ImportPlan importPlan;
        SavePlan savePlan;
        DefaultAsset timelineFolderAsset;
        string timelineFolderOutside = "";
        TimelinePlan timelinePlan;
        string materialsFile = "";
        string materialsProblem;
        List<MaterialImporter.ExportMaterial> materialMatches;
        string physicsProblem;
        List<PhysicsImporter.ExportPhysics> physicsMatches;
        string status = "Ready.";

        // The parts of the frame that change.
        VisualElement sidebar, stepsCard, stepsBody, pageBody, noticesPanel, topBar;
        ScrollView pageScroll;
        Label titleLabel, guideLabel, statusLabel;
        TfIconElement titleIcon;
        Button noticesButton, focusButton;
        readonly Dictionary<Page, VisualElement> pageRows = new Dictionary<Page, VisualElement>();
        string shownStatus, pageSignature;
        int shownNotices = -1;
        bool frameHooked;

        public static bool ReduceMotion
        {
            get => EditorPrefs.GetBool("TerraForge.ReduceMotion", false);
            set => EditorPrefs.SetBool("TerraForge.ReduceMotion", value);
        }

        static bool ShowSteps
        {
            get => EditorPrefs.GetBool("TerraForge.ShowSteps", true);
            set => EditorPrefs.SetBool("TerraForge.ShowSteps", value);
        }

        static bool FocusMode
        {
            get => EditorPrefs.GetBool("TerraForge.FocusMode", false);
            set => EditorPrefs.SetBool("TerraForge.FocusMode", value);
        }

        [MenuItem("Window/TerraForge")]
        public static void Open()
        {
            var w = GetWindow<TerraForgeWindow>();
            w.titleContent = new GUIContent("TerraForge", "TerraForge companion: edit your TerraForge scene in Unity.");
            w.minSize = new Vector2(600, 460);
        }

        [MenuItem("TerraForge/Open TerraForge window", false, -20)]
        static void OpenFromMenu() => Open();

        /// <summary>Open the window on the Start here page.</summary>
        [MenuItem("TerraForge/Tutorials and help", false, -19)]
        static void OpenHelp()
        {
            Open();
            GetWindow<TerraForgeWindow>().GoTo(Page.Start);
        }

        [MenuItem("TerraForge/Glossary", false, -17)]
        static void OpenGlossary()
        {
            Open();
            GetWindow<TerraForgeWindow>().GoTo(Page.Glossary);
        }

        void OnEnable()
        {
            string saved = EditorPrefs.GetString("TerraForge.Page", nameof(Page.Start));
            if (!Enum.TryParse(saved, out page)) page = Page.Start;
        }

        void OnDisable()
        {
            Brushes.Settings.active = BrushKind.None;
            Brushes.Settings.Save();
        }

        void OnSelectionChange() => Repaint();
        void OnHierarchyChange() => Repaint();

        static PageInfo Info(Page p)
        {
            foreach (var info in Pages)
                if (info.page == p) return info;
            return Pages[0];
        }

        TerraForgeScene CurrentScene()
        {
            var all = TerraForgeFind.All<TerraForgeScene>();
            if (all.Length == 0) return null;
            var selected = Selection.activeGameObject != null ? Selection.activeGameObject.GetComponentInParent<TerraForgeScene>() : null;
            return selected != null ? selected : all[0];
        }

        void GoTo(Page p)
        {
            if (p == page && pageBody != null) return;
            page = p;
            EditorPrefs.SetString("TerraForge.Page", page.ToString());
            Brushes.Settings.active = BrushKind.None;
            moreSettings = false;
            SceneView.RepaintAll();
            ShowPage();
        }

        // ---------- building the frame ----------

        void CreateGUI() => BuildFrame();

        /// <summary>Builds the whole window again, for example after the theme changes.</summary>
        void BuildFrame()
        {
            var root = rootVisualElement;
            root.Clear();
            pageRows.Clear();
            var p = TfUi.Pal;
            root.style.backgroundColor = p.panel;
            root.style.flexDirection = FlexDirection.Column;
            root.focusable = true;

            root.Add(BuildTopBar());

            var main = new VisualElement { style = { flexDirection = FlexDirection.Row, flexGrow = 1, flexShrink = 1 } };
            sidebar = BuildSidebar();
            main.Add(sidebar);

            var content = new VisualElement { style = { flexGrow = 1, flexShrink = 1 } };
            var header = new VisualElement();
            TfUi.Pad(header, 14, 18);
            header.style.paddingBottom = 6f;
            var titleRow = new VisualElement { style = { flexDirection = FlexDirection.Row, alignItems = Align.Center } };
            titleIcon = new TfIconElement(TfIcon.Home, p.accent, 22f);
            titleIcon.style.marginRight = 10f;
            titleRow.Add(titleIcon);
            titleLabel = TfUi.Text("", TfUi.TitleSize, p.text, bold: true, wrap: false);
            titleRow.Add(titleLabel);
            header.Add(titleRow);
            guideLabel = TfUi.Text("", TfUi.BodySize, p.text2);
            guideLabel.style.marginTop = 4f;
            header.Add(guideLabel);
            content.Add(header);

            stepsCard = BuildStepsCard();
            content.Add(stepsCard);

            pageScroll = new ScrollView(ScrollViewMode.Vertical) { style = { flexGrow = 1 } };
            pageBody = new VisualElement();
            TfUi.Pad(pageBody, 6, 18);
            pageBody.style.paddingBottom = 18f;
            pageScroll.Add(pageBody);
            content.Add(pageScroll);
            main.Add(content);
            root.Add(main);

            noticesPanel = new VisualElement();
            noticesPanel.style.backgroundColor = p.raised;
            noticesPanel.style.borderTopColor = p.border;
            noticesPanel.style.borderTopWidth = 1f;
            TfUi.Pad(noticesPanel, 8, 14);
            noticesPanel.style.display = DisplayStyle.None;
            root.Add(noticesPanel);
            root.Add(BuildStatusBar());

            shownStatus = null;
            shownNotices = -1;
            ApplyFocusMode();
            ShowPage();
            if (!frameHooked)
            {
                frameHooked = true;
                root.RegisterCallback<KeyDownEvent>(OnKey, TrickleDown.TrickleDown);
                root.schedule.Execute(Tick).Every(250);
            }
        }

        VisualElement BuildTopBar()
        {
            var p = TfUi.Pal;
            topBar = new VisualElement();
            topBar.style.flexDirection = FlexDirection.Row;
            topBar.style.alignItems = Align.Center;
            topBar.style.backgroundColor = p.background;
            topBar.style.borderBottomColor = p.border;
            topBar.style.borderBottomWidth = 1f;
            TfUi.Pad(topBar, 6, 12);
            topBar.style.minHeight = 40f;

            var mark = new TfIconElement(TfIcon.Terrain, p.accent, 20f);
            mark.style.marginRight = 8f;
            topBar.Add(mark);
            topBar.Add(TfUi.Text("TerraForge", 15f, p.text, bold: true, wrap: false));
            var sub = TfUi.Text("for Unity", TfUi.SmallSize, p.text2, wrap: false);
            sub.style.marginLeft = 6f;
            sub.style.marginTop = 3f;
            topBar.Add(sub);
            topBar.Add(TfUi.Grow());

            var glossary = TfUi.Button("Glossary", "Key words in plain language. Key: F1.", () => GoTo(Page.Glossary), TfButtonStyle.Quiet, TfIcon.Glossary);
            var keys = TfUi.Button("Shortcuts", "Every key this window and the Scene view use. Key: Ctrl+/ (Cmd+/ on a Mac).", () => GoTo(Page.Keys), TfButtonStyle.Quiet, TfIcon.Keys);
            focusButton = TfUi.Button("Focus", "Hides the page list and the step-by-step panel, so only the page shows. Key: F11.", ToggleFocus, TfButtonStyle.Quiet, TfIcon.Focus);
            keys.style.marginLeft = 4f;
            focusButton.style.marginLeft = 4f;
            topBar.Add(glossary);
            topBar.Add(keys);
            topBar.Add(focusButton);
            return topBar;
        }

        VisualElement BuildSidebar()
        {
            var p = TfUi.Pal;
            var side = new VisualElement();
            side.style.width = 196f;
            side.style.flexShrink = 0;
            side.style.backgroundColor = p.background;
            side.style.borderRightColor = p.border;
            side.style.borderRightWidth = 1f;
            var scroll = new ScrollView(ScrollViewMode.Vertical) { style = { flexGrow = 1 } };
            var list = new VisualElement();
            TfUi.Pad(list, 6, 6);
            foreach (var info in Pages)
            {
                if (!string.IsNullOrEmpty(info.group))
                {
                    var g = TfUi.Text(info.group.ToUpperInvariant(), 10.5f, p.text2, bold: true, wrap: false);
                    TfUi.Margin(g, list.childCount == 0 ? 6 : 14, 0, 4, 8);
                    g.style.letterSpacing = 0.6f;
                    list.Add(g);
                }
                list.Add(PageRow(info));
            }
            scroll.Add(list);
            side.Add(scroll);
            return side;
        }

        VisualElement PageRow(PageInfo info)
        {
            var p = TfUi.Pal;
            var row = new VisualElement { tooltip = info.tip };
            row.style.flexDirection = FlexDirection.Row;
            row.style.alignItems = Align.Center;
            row.style.minHeight = 30f;
            TfUi.Round(row, 5);
            TfUi.Pad(row, 4, 8);
            row.style.marginBottom = 1f;
            row.style.borderLeftWidth = 3f;
            row.style.borderLeftColor = Color.clear;
            var icon = new TfIconElement(info.icon, TfTheme.KindColour(info.kind, p.dark), 16f);
            icon.style.marginRight = 9f;
            row.Add(icon);
            var label = TfUi.Text(info.label, TfUi.BodySize, p.text, wrap: false);
            label.pickingMode = PickingMode.Ignore;
            row.Add(label);
            row.RegisterCallback<ClickEvent>(_ => GoTo(info.page));
            row.RegisterCallback<PointerEnterEvent>(_ => { if (info.page != page) row.style.backgroundColor = p.hover; });
            row.RegisterCallback<PointerLeaveEvent>(_ => { if (info.page != page) row.style.backgroundColor = Color.clear; });
            pageRows[info.page] = row;
            return row;
        }

        VisualElement BuildStepsCard()
        {
            var p = TfUi.Pal;
            var card = new VisualElement();
            TfUi.Margin(card, 4, 18, 8, 18);
            card.style.backgroundColor = p.raised;
            TfUi.Border(card, p.border);
            TfUi.Round(card, 6);

            var head = new VisualElement { style = { flexDirection = FlexDirection.Row, alignItems = Align.Center } };
            TfUi.Pad(head, 6, 10);
            var chevron = new TfIconElement(TfIcon.Arrow, p.text2, 11f);
            chevron.style.marginRight = 8f;
            head.Add(chevron);
            head.Add(new TfIconElement(TfIcon.Start, TfTheme.KindColour(TfKind.Start, p.dark), 15f) { style = { marginRight = 8f } });
            var title = TfUi.Text("Step by step", TfUi.BodySize, p.text, bold: true, wrap: false);
            title.pickingMode = PickingMode.Ignore;
            head.Add(title);
            head.Add(TfUi.Grow());
            var full = TfUi.Button("Open the full guide", "Opens Tutorials.md, every tutorial in one file, in your text or Markdown viewer.", Tutorials.OpenFile, TfButtonStyle.Quiet);
            head.Add(full);
            head.tooltip = "How to do this, one step at a time. Fold it away once you know it; it stays folded on every page.";
            card.Add(head);

            stepsBody = new ScrollView(ScrollViewMode.Vertical);
            stepsBody.style.maxHeight = 220f;
            TfUi.Pad(stepsBody, 4, 14);
            stepsBody.style.paddingBottom = 10f;
            stepsBody.style.borderTopColor = p.border;
            stepsBody.style.borderTopWidth = 1f;
            card.Add(stepsBody);

            void Apply()
            {
                stepsBody.style.display = ShowSteps ? DisplayStyle.Flex : DisplayStyle.None;
                chevron.style.rotate = new Rotate(new Angle(ShowSteps ? 90f : 0f, AngleUnit.Degree));
            }
            head.RegisterCallback<ClickEvent>(e =>
            {
                if (e.target is VisualElement t && full.Contains(t)) return;
                ShowSteps = !ShowSteps;
                Apply();
            });
            Apply();
            return card;
        }

        VisualElement BuildStatusBar()
        {
            var p = TfUi.Pal;
            var bar = new VisualElement();
            bar.style.flexDirection = FlexDirection.Row;
            bar.style.alignItems = Align.Center;
            bar.style.backgroundColor = p.background;
            bar.style.borderTopColor = p.border;
            bar.style.borderTopWidth = 1f;
            TfUi.Pad(bar, 4, 12);
            bar.style.minHeight = 30f;
            statusLabel = TfUi.Text("", TfUi.SmallSize + 0.5f, p.text2);
            statusLabel.style.flexGrow = 1;
            statusLabel.style.flexShrink = 1;
            bar.Add(statusLabel);
            noticesButton = TfUi.Button("Notices: 0", "Messages that need no action right now. Nothing pops up over your work.", ToggleNotices, TfButtonStyle.Quiet);
            bar.Add(noticesButton);
            return bar;
        }

        // ---------- showing a page ----------

        void ShowPage()
        {
            if (pageBody == null) return;
            var p = TfUi.Pal;
            var info = Info(page);
            foreach (var pair in pageRows)
            {
                bool on = pair.Key == page;
                pair.Value.style.backgroundColor = on ? p.accentSoft : Color.clear;
                pair.Value.style.borderLeftColor = on ? p.accent : Color.clear;
                var label = pair.Value.Q<Label>();
                if (label != null) label.style.unityFontStyleAndWeight = on ? FontStyle.Bold : FontStyle.Normal;
            }
            titleLabel.text = info.label;
            titleIcon.Set(info.icon, TfTheme.KindColour(info.kind, p.dark));
            guideLabel.text = info.guide;
            FillSteps(info.tutorial);
            pageBody.Clear();
            pageSignature = PageSignature();
            pageBody.Add(BuildPage());
            pageScroll.scrollOffset = Vector2.zero;
        }

        /// <summary>The page itself, built in UI Toolkit, with a warning on top when other ground hides the TerraForge scene.</summary>
        VisualElement BuildPage()
        {
            var body = BuildPageBody();
            if (!ShowsGround(page)) return body;
            var inTheWay = GroundOverlap.InTheWay();
            if (inTheWay.Count == 0) return body;
            var wrap = new VisualElement();
            string what = inTheWay.Count == 1 ? "is" : "are";
            wrap.Add(TfUi.Notice($"{GroundOverlap.Names(inTheWay)} {what} not part of the TerraForge scene but sit{(inTheWay.Count == 1 ? "s" : "")} over its ground. "
                + "Two grounds in one place hide each other: from further away the higher one covers the grass and objects, and from close up it disappears.",
                TfNotice.Warning,
                TfUi.Button("Hide them", "Turns those objects off. Nothing is deleted, and Edit > Undo turns them back on.", () =>
                {
                    GroundOverlap.Hide(inTheWay);
                    status = $"Hid {GroundOverlap.Names(inTheWay)}. Edit > Undo shows {(inTheWay.Count == 1 ? "it" : "them")} again.";
                    RebuildPage();
                }, TfButtonStyle.Primary, TfIcon.Look)));
            wrap.Add(TfUi.Space(8));
            wrap.Add(body);
            return wrap;
        }

        /// <summary>Pages about the scene's ground, where ground in the way matters.</summary>
        static bool ShowsGround(Page p) =>
            p == Page.Start || p == Page.Scene || p == Page.Ground || p == Page.GroundPaint ||
            p == Page.Objects || p == Page.Plants || p == Page.Water;

        double overlapCheckedAt = -1;
        string overlapSignature = "";

        /// <summary>Which objects are in the way, looked for at most once a second.</summary>
        string OverlapSignature()
        {
            double now = EditorApplication.timeSinceStartup;
            if (now - overlapCheckedAt < 1.0) return overlapSignature;
            overlapCheckedAt = now;
            overlapSignature = string.Join(",", GroundOverlap.InTheWay().Select(o => o.GetHashCode()));
            return overlapSignature;
        }

        VisualElement BuildPageBody()
        {
            switch (page)
            {
                case Page.Start: return StartPage();
                case Page.Scene: return ScenePageNative();
                case Page.Library: return LibraryPageNative();
                case Page.Water: return WaterPageNative();
                case Page.Pictures: return PicturesPageNative();
                case Page.Ground: return GroundPage();
                case Page.Model: return ModelPage();
                case Page.ModelPaint: return ModelPaintPage();
                case Page.Materials: return MaterialsPage();
                case Page.Characters: return CharactersPage();
                case Page.Animate: return AnimatePage();
                case Page.Effects: return EffectsPageNative();
                case Page.Sound: return SoundPage();
                case Page.Objects: return ObjectsPageNative();
                case Page.Plants: return PlantsPageNative();
                case Page.GroundPaint: return GroundPaintPageNative();
                case Page.SkyAndWeather: return WeatherPage();
                case Page.Look: return LookPageNative();
                case Page.Glossary: return GlossaryPage();
                case Page.Keys: return KeysPage();
                case Page.Settings: return SettingsPage();
            }
            return TfUi.Notice("This page is not ready yet.", TfNotice.Info);
        }

        void FillSteps(string heading)
        {
            var p = TfUi.Pal;
            stepsCard.style.display = heading == null || FocusMode ? DisplayStyle.None : DisplayStyle.Flex;
            stepsBody.Clear();
            if (heading == null) return;
            var lines = Tutorials.Section(heading);
            if (lines == null)
            {
                stepsBody.Add(TfUi.Text("The tutorial file (Documentation~/Tutorials.md in this package) was not found. "
                    + "It is in the TerraForge repository at unity/com.terraforge.companion/Documentation~/Tutorials.md.", TfUi.BodySize, p.text2));
                return;
            }
            foreach (var line in lines)
            {
                if (line.Length == 0) { stepsBody.Add(TfUi.Space(6)); continue; }
                bool code = line.StartsWith("      ");
                var l = TfUi.Text(code ? line.Trim() : line, TfUi.BodySize, code ? p.text2 : p.text);
                l.enableRichText = true;
                l.style.marginBottom = 2f;
                if (code) l.style.marginLeft = 18f;
                stepsBody.Add(l);
            }
        }

        /// <summary>
        /// A short text that changes when what a rebuilt page shows changes (a part added to the
        /// scene, a check fixed). The page is built again when it does.
        /// </summary>
        string PageSignature() =>
            ShowsGround(page) ? PageSignatureBody() + "|overlap:" + OverlapSignature() : PageSignatureBody();

        string PageSignatureBody()
        {
            switch (page)
            {
                case Page.Start: return StartSignature();
                case Page.Scene: return SceneSignature();
                case Page.Library: return LibrarySignature();
                case Page.Water: return WaterSignature();
                case Page.Pictures: return PicturesSignature();
                case Page.Ground: return GroundSignature();
                case Page.Model: return ModelSignature();
                case Page.ModelPaint: return ModelPaintSignature();
                case Page.Materials: return MaterialsSignature();
                case Page.Characters: return CharactersSignature();
                case Page.Animate: return AnimateSignature();
                case Page.Effects: return EffectsSignature();
                case Page.Sound: return SoundSignature();
                case Page.Objects: return ObjectsSignature();
                case Page.Plants: return PlantsSignature();
                case Page.GroundPaint: return GroundPaintSignature();
                case Page.SkyAndWeather: return WeatherSignature();
                case Page.Look: return LookSignature();
                default: return "";
            }
        }

        void Tick()
        {
            if (!string.IsNullOrEmpty(Brushes.LastAction))
            {
                status = Brushes.LastAction;
                Brushes.LastAction = "";
            }
            if (!string.IsNullOrEmpty(ModelPaintTool.LastAction))
            {
                status = ModelPaintTool.LastAction;
                ModelPaintTool.LastAction = "";
            }
            if (statusLabel != null && status != shownStatus)
            {
                shownStatus = status;
                statusLabel.text = status;
            }
            int n = TerraForgeNotices.Items.Count;
            if (noticesButton != null && n != shownNotices)
            {
                shownNotices = n;
                TfUi.SetLabel(noticesButton, $"Notices: {n}");
                if (noticesPanel.style.display == DisplayStyle.Flex) FillNotices();
            }
            if (pageBody != null && PageSignature() != pageSignature)
                RebuildPage();
        }

        void ToggleNotices()
        {
            bool show = noticesPanel.style.display != DisplayStyle.Flex;
            noticesPanel.style.display = show ? DisplayStyle.Flex : DisplayStyle.None;
            if (show) FillNotices();
        }

        void FillNotices()
        {
            var p = TfUi.Pal;
            noticesPanel.Clear();
            if (TerraForgeNotices.Items.Count == 0)
            {
                noticesPanel.Add(TfUi.Hint("No notices. Messages that need no action right now wait here instead of popping up."));
                return;
            }
            foreach (var item in TerraForgeNotices.Items)
                noticesPanel.Add(TfUi.Text("•  " + item, TfUi.SmallSize + 0.5f, p.text));
            var clear = TfUi.Button("Clear notices", "Empties the Notices list.", () =>
            {
                TerraForgeNotices.Items.Clear();
                FillNotices();
            }, TfButtonStyle.Quiet);
            clear.style.alignSelf = Align.FlexStart;
            clear.style.marginTop = 6f;
            noticesPanel.Add(clear);
        }

        // ---------- help tools and keys ----------

        void ToggleFocus()
        {
            FocusMode = !FocusMode;
            ApplyFocusMode();
            status = FocusMode ? "Focus mode: only the page shows. F11 or Focus brings the rest back." : "Focus mode is off.";
        }

        void ApplyFocusMode()
        {
            bool focus = FocusMode;
            if (sidebar != null) sidebar.style.display = focus ? DisplayStyle.None : DisplayStyle.Flex;
            if (stepsCard != null) stepsCard.style.display = focus || Info(page).tutorial == null ? DisplayStyle.None : DisplayStyle.Flex;
            if (focusButton != null)
            {
                TfUi.SetLabel(focusButton, focus ? "Focus: on" : "Focus");
                focusButton.style.backgroundColor = focus ? TfUi.Pal.accentSoft : Color.clear;
            }
        }

        void OnKey(KeyDownEvent e)
        {
            if (e.keyCode == KeyCode.F1)
            {
                GoTo(Page.Glossary);
                e.StopPropagation();
            }
            else if (e.keyCode == KeyCode.F11)
            {
                ToggleFocus();
                e.StopPropagation();
            }
            else if (e.keyCode == KeyCode.Slash && e.actionKey)
            {
                GoTo(Page.Keys);
                e.StopPropagation();
            }
            else if (e.keyCode == KeyCode.Escape && Brushes.Settings.active != BrushKind.None)
            {
                Brushes.Settings.active = BrushKind.None;
                status = "Brush stopped.";
                SceneView.RepaintAll();
                e.StopPropagation();
            }
        }
    }
}
