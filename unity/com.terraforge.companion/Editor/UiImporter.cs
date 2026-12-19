using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using TMPro;
using UnityEditor;
using UnityEngine;
using UnityEngine.EventSystems;
using UnityEngine.UI;

namespace TerraForge.EditorTools
{
    /// <summary>
    /// Builds the game UI from TerraForge's File > Export game UI (screens.json, described in
    /// docs/GAME-UI.md) as uGUI: a Canvas per screen with a Canvas Scaler set to the same reference
    /// size, TextMeshPro text, Buttons, Sliders, Toggles, filled bars, and Horizontal, Vertical and
    /// Grid Layout Groups. TerraForge's y runs down and Unity's up, so the down axis is turned over.
    /// </summary>
    public static class UiImporter
    {
        const string RootName = "TerraForge UI";

        [MenuItem("TerraForge/Build game UI from screens.json", false, 40)]
        static void BuildFromMenu()
        {
            string path = EditorUtility.OpenFilePanel("Pick the screens.json from TerraForge's exports/game_ui folder", "", "json");
            if (string.IsNullOrEmpty(path)) return;
            var root = Build(path, out string problem);
            if (root == null)
            {
                EditorUtility.DisplayDialog("TerraForge", problem, "OK");
                return;
            }
            Selection.activeGameObject = root;
            Debug.Log($"TerraForge: built {root.transform.childCount} screens from {path}.");
        }

        /// <summary>Builds every screen under a new "TerraForge UI" object. Null with a reason if the file can't be read.</summary>
        public static GameObject Build(string screensJson, out string problem)
        {
            problem = null;
            object doc;
            try { doc = MiniJson.Parse(File.ReadAllText(screensJson)); }
            catch (Exception e) { problem = "screens.json could not be read: " + e.Message; return null; }
            if (!(doc is Dictionary<string, object> d) || !(d.TryGetValue("screens", out object so) && so is List<object> screens))
            {
                problem = "This file has no screens. Pick the screens.json in TerraForge's exports/game_ui folder.";
                return null;
            }
            var scaling = Dict(d, "scaling");
            var reference = Vec2(scaling, "reference", new Vector2(1920, 1080));
            var fit = Dict(scaling, "fit");
            bool grow = Str(fit, "fit") != "same_size";
            float follow = Num(fit, "follow", 0.5f);

            var root = new GameObject(RootName);
            Undo.RegisterCreatedObjectUndo(root, "Build TerraForge game UI");
            root.AddComponent<TerraForgeUiEvents>();
            if (TerraForgeFind.All<EventSystem>().Length == 0)
            {
                var es = new GameObject("EventSystem", typeof(EventSystem), typeof(StandaloneInputModule));
                Undo.RegisterCreatedObjectUndo(es, "Build TerraForge game UI");
            }
            int order = 0;
            foreach (var s in screens.OfType<Dictionary<string, object>>())
            {
                var go = new GameObject(Str(s, "name"), typeof(RectTransform));
                go.transform.SetParent(root.transform, false);
                var canvas = go.AddComponent<Canvas>();
                canvas.renderMode = RenderMode.ScreenSpaceOverlay;
                bool pauses = Bool(s, "pauses_game");
                // Screens that pause the game draw on top, as in TerraForge.
                canvas.sortingOrder = (pauses ? 100 : 0) + order++;
                var scaler = go.AddComponent<CanvasScaler>();
                if (grow)
                {
                    scaler.uiScaleMode = CanvasScaler.ScaleMode.ScaleWithScreenSize;
                    scaler.referenceResolution = reference;
                    scaler.screenMatchMode = CanvasScaler.ScreenMatchMode.MatchWidthOrHeight;
                    scaler.matchWidthOrHeight = follow;
                }
                else scaler.uiScaleMode = CanvasScaler.ScaleMode.ConstantPixelSize;
                go.AddComponent<GraphicRaycaster>();
                go.AddComponent<TerraForgeUiScreen>().pausesGame = pauses;
                var area = (RectTransform)go.transform;
                float margin = Num(scaling, "safe_margin", 0f) / 100f * Mathf.Min(reference.x, reference.y);
                RectTransform parent = area;
                if (margin > 0f)
                {
                    parent = NewRect("Safe area", area);
                    Stretch(parent, margin);
                }
                if (Bool(s, "dim_behind"))
                {
                    var dim = NewRect("Dim", area);
                    dim.SetAsFirstSibling();
                    Stretch(dim, 0f);
                    dim.gameObject.AddComponent<Image>().color = new Color(0f, 0f, 0f, 0.5f);
                }
                foreach (var e in List(s, "elements")) Element(e, parent, null);
                go.SetActive(Bool(s, "shown_at_start"));
            }
            return root;
        }

        static RectTransform NewRect(string name, Transform parent)
        {
            var go = new GameObject(string.IsNullOrWhiteSpace(name) ? "Element" : name.Trim(), typeof(RectTransform));
            go.layer = 5; // UI
            go.transform.SetParent(parent, false);
            return (RectTransform)go.transform;
        }

        static void Stretch(RectTransform rt, float gap)
        {
            rt.anchorMin = Vector2.zero;
            rt.anchorMax = Vector2.one;
            rt.offsetMin = new Vector2(gap, gap);
            rt.offsetMax = new Vector2(-gap, -gap);
        }

        /// <summary>Anchors, pivot and offsets from one TerraForge axis. y runs down in TerraForge.</summary>
        static void Place(RectTransform rt, Dictionary<string, object> place)
        {
            Vector2 aMin = Vector2.zero, aMax = Vector2.zero, oMin = Vector2.zero, oMax = Vector2.zero, pivot = new Vector2(0.5f, 0.5f);
            for (int a = 0; a < 2; a++)
            {
                var ax = Dict(place, a == 0 ? "x" : "y");
                bool down = a == 1;
                if (Str(ax, "how") == "stretch")
                {
                    float from = Num(ax, "from", 0f), to = Num(ax, "to", 1f);
                    float sg = Num(ax, "start_gap", 0f), eg = Num(ax, "end_gap", 0f);
                    if (!down) { aMin.x = from; aMax.x = to; oMin.x = sg; oMax.x = -eg; }
                    else { aMin.y = 1f - to; aMax.y = 1f - from; oMin.y = eg; oMax.y = -sg; }
                }
                else
                {
                    float at = Num(ax, "at", 0.5f), pv = Num(ax, "pivot", at), pos = Num(ax, "pos", 0f), size = Num(ax, "size", 100f);
                    float start = pos - pv * size;
                    if (!down) { aMin.x = aMax.x = at; pivot.x = pv; oMin.x = start; oMax.x = start + size; }
                    else { aMin.y = aMax.y = 1f - at; pivot.y = 1f - pv; oMax.y = -start; oMin.y = -start - size; }
                }
            }
            rt.pivot = pivot;
            rt.anchorMin = aMin;
            rt.anchorMax = aMax;
            rt.offsetMin = oMin;
            rt.offsetMax = oMax;
        }

        static Sprite RoundedSprite() => AssetDatabase.GetBuiltinExtraResource<Sprite>("UI/Skin/UISprite.psd");

        static Image Look(GameObject go, Dictionary<string, object> look, Color? fill = null)
        {
            var c = fill ?? Colour(look, "fill", new Color(0.09f, 0.11f, 0.13f, 0.86f));
            var img = go.AddComponent<Image>();
            img.color = c;
            if (Num(look, "corner", 0f) > 0f)
            {
                img.sprite = RoundedSprite();
                img.type = Image.Type.Sliced;
                // The built-in sprite's corners are about 10 px; scale them to the asked size.
                img.pixelsPerUnitMultiplier = Mathf.Max(0.05f, 10f / Num(look, "corner", 10f));
            }
            if (Num(look, "border", 0f) > 0f)
            {
                var o = go.AddComponent<Outline>();
                o.effectColor = Colour(look, "border_colour", Color.white);
                float w = Num(look, "border", 1f);
                o.effectDistance = new Vector2(w, -w);
            }
            return img;
        }

        static TextMeshProUGUI MakeText(GameObject go, string text, Dictionary<string, object> style)
        {
            var t = go.AddComponent<TextMeshProUGUI>();
            float size = Num(style, "size", 28f);
            t.text = FillWithZero(text);
            t.fontSize = size;
            t.color = Colour(style, "colour", Color.white);
            var align = style.TryGetValue("align", out object ao) && ao is List<object> al && al.Count == 2 ? al.Select(x => x as string).ToArray() : new[] { "centre", "centre" };
            t.alignment = Alignment(align[0], align[1]);
            var overflow = Dict(style, "overflow");
            switch (Str(overflow, "when_too_long"))
            {
                case "wrap":
                    t.textWrappingMode = TextWrappingModes.Normal;
                    break;
                case "cut_off":
                    t.textWrappingMode = TextWrappingModes.NoWrap;
                    t.overflowMode = TextOverflowModes.Ellipsis;
                    break;
                default:
                    t.textWrappingMode = TextWrappingModes.Normal;
                    t.enableAutoSizing = true;
                    t.fontSizeMax = size;
                    t.fontSizeMin = Mathf.Min(size, Num(overflow, "smallest", 18f));
                    break;
            }
            if (Bool(style, "outline")) go.AddComponent<TerraForgeUiOutline>();
            if (Bool(style, "shadow"))
            {
                var sh = go.AddComponent<Shadow>();
                sh.effectColor = new Color(0f, 0f, 0f, 0.6f);
                sh.effectDistance = new Vector2(2f, -3f);
            }
            if (text != null && text.Contains("{"))
                go.AddComponent<TerraForgeUiBinding>().template = text;
            t.raycastTarget = false;
            return t;
        }

        static TextAlignmentOptions Alignment(string across, string down)
        {
            int h = across == "start" ? 0 : across == "end" ? 2 : 1;
            int v = down == "start" ? 0 : down == "end" ? 2 : 1;
            var table = new[,]
            {
                { TextAlignmentOptions.TopLeft, TextAlignmentOptions.Top, TextAlignmentOptions.TopRight },
                { TextAlignmentOptions.Left, TextAlignmentOptions.Center, TextAlignmentOptions.Right },
                { TextAlignmentOptions.BottomLeft, TextAlignmentOptions.Bottom, TextAlignmentOptions.BottomRight },
            };
            return table[v, h];
        }

        static TextAnchor Anchor(string across, string down)
        {
            int h = across == "start" ? 0 : across == "end" ? 2 : 1;
            int v = down == "start" ? 0 : down == "end" ? 2 : 1;
            return (TextAnchor)(v * 3 + h);
        }

        /// <summary>Text as it shows before any value is set: every {Name} reads 0.</summary>
        static string FillWithZero(string text)
        {
            return TerraForgeUiEvents.FillWith(text, _ => 0f);
        }

        static void Element(Dictionary<string, object> e, RectTransform parent, Dictionary<string, object> group)
        {
            if (e.TryGetValue("shown", out object sh) && sh is bool shown && !shown) return;
            var kind = Dict(e, "kind");
            var rt = NewRect(Str(e, "name"), parent);
            var go = rt.gameObject;
            var place = Dict(e, "place");
            if (group == null) Place(rt, place);
            else
            {
                var le = go.AddComponent<LayoutElement>();
                var fill = e.TryGetValue("fill", out object fo) && fo is List<object> fl && fl.Count == 2 ? fl : new List<object> { false, false };
                var x = Dict(place, "x");
                var y = Dict(place, "y");
                if (Str(x, "how") != "stretch") le.preferredWidth = Num(x, "size", 100f);
                if (Str(y, "how") != "stretch") le.preferredHeight = Num(y, "size", 100f);
                le.flexibleWidth = fill[0] is bool fx && fx ? 1f : 0f;
                le.flexibleHeight = fill[1] is bool fy && fy ? 1f : 0f;
            }
            Dictionary<string, object> inner = null;
            switch (Str(kind, "kind"))
            {
                case "panel":
                    Look(go, kind).raycastTarget = false;
                    break;
                case "text":
                    MakeText(go, Str(kind, "text"), Dict(kind, "style"));
                    break;
                case "button":
                {
                    var look = Dict(kind, "look");
                    var img = Look(go, look);
                    var button = go.AddComponent<Button>();
                    button.targetGraphic = img;
                    var cb = button.colors;
                    Color baseColour = img.color;
                    img.color = Color.white;
                    cb.normalColor = baseColour;
                    cb.highlightedColor = Color.Lerp(baseColour, Color.white, 0.15f);
                    cb.selectedColor = cb.highlightedColor;
                    cb.pressedColor = Color.Lerp(baseColour, Color.black, 0.2f);
                    button.colors = cb;
                    var label = NewRect("Text", rt);
                    Stretch(label, 12f);
                    MakeText(label.gameObject, Str(kind, "text"), Dict(kind, "style"));
                    var tf = go.AddComponent<TerraForgeUiButton>();
                    tf.actionsJson = kind.TryGetValue("actions", out object acts) ? MiniJson.Write(acts) : "[]";
                    break;
                }
                case "bar":
                {
                    Look(go, Dict(kind, "back")).raycastTarget = false;
                    var fill = NewRect("Fill", rt);
                    Stretch(fill, 0f);
                    var img = Look(fill.gameObject, Dict(kind, "back"), Colour(kind, "fill", Color.green));
                    img.type = Image.Type.Filled;
                    img.fillMethod = Image.FillMethod.Horizontal;
                    img.fillAmount = 0f;
                    img.raycastTarget = false;
                    var b = fill.gameObject.AddComponent<TerraForgeUiBinding>();
                    b.valueName = Str(kind, "value");
                    b.max = Num(kind, "max", 100f);
                    break;
                }
                case "slider":
                {
                    var made = DefaultControls.CreateSlider(Resources());
                    Adopt(made, rt);
                    var slider = go.GetComponent<Slider>();
                    slider.minValue = Num(kind, "min", 0f);
                    slider.maxValue = Num(kind, "max", 1f);
                    slider.value = Num(kind, "start", 1f);
                    var fillImg = slider.fillRect != null ? slider.fillRect.GetComponent<Image>() : null;
                    if (fillImg != null) fillImg.color = Colour(kind, "fill", new Color(0.44f, 0.66f, 0.86f));
                    go.AddComponent<TerraForgeUiBinding>().valueName = Str(kind, "value");
                    break;
                }
                case "toggle":
                {
                    var made = DefaultControls.CreateToggle(Resources());
                    Adopt(made, rt);
                    var toggle = go.GetComponent<Toggle>();
                    toggle.isOn = Bool(kind, "start_on");
                    // Swap the built-in label for TextMeshPro.
                    var old = go.GetComponentInChildren<Text>(true);
                    if (old != null)
                    {
                        var lrt = (RectTransform)old.transform;
                        var lgo = old.gameObject;
                        UnityEngine.Object.DestroyImmediate(old);
                        MakeText(lgo, Str(kind, "text"), Dict(kind, "style"));
                        lrt.offsetMin = new Vector2(Mathf.Max(lrt.offsetMin.x, 28f), lrt.offsetMin.y);
                    }
                    go.AddComponent<TerraForgeUiBinding>().valueName = Str(kind, "value");
                    break;
                }
                case "group":
                {
                    var look = Dict(kind, "look");
                    if (Colour(look, "fill", Color.clear).a > 0f) Look(go, look).raycastTarget = false;
                    // The arrangement is its own object: {"arrange": "grid", "columns": 3}.
                    var arrangeObj = Dict(kind, "arrange");
                    var arrange = Str(arrangeObj, "arrange");
                    int pad = Mathf.RoundToInt(Num(kind, "padding", 0f));
                    float gap = Num(kind, "gap", 16f);
                    var align = kind.TryGetValue("align", out object ao) && ao is List<object> al && al.Count == 2 ? al.Select(x => x as string).ToArray() : new[] { "centre", "centre" };
                    LayoutGroup lg;
                    if (arrange == "grid")
                    {
                        var g = go.AddComponent<GridLayoutGroup>();
                        g.spacing = new Vector2(gap, gap);
                        g.constraint = GridLayoutGroup.Constraint.FixedColumnCount;
                        g.constraintCount = Mathf.Max(1, Mathf.RoundToInt(Num(arrangeObj, "columns", 3f)));
                        g.cellSize = GridCell(List(e, "children"));
                        lg = g;
                    }
                    else
                    {
                        HorizontalOrVerticalLayoutGroup hv = arrange == "row" ? go.AddComponent<HorizontalLayoutGroup>() : go.AddComponent<VerticalLayoutGroup>();
                        hv.spacing = gap;
                        hv.childControlWidth = true;
                        hv.childControlHeight = true;
                        hv.childForceExpandWidth = false;
                        hv.childForceExpandHeight = false;
                        lg = hv;
                    }
                    lg.padding = new RectOffset(pad, pad, pad, pad);
                    lg.childAlignment = Anchor(align[0], align[1]);
                    if (Bool(kind, "fit_contents"))
                    {
                        var f = go.AddComponent<ContentSizeFitter>();
                        f.horizontalFit = ContentSizeFitter.FitMode.PreferredSize;
                        f.verticalFit = ContentSizeFitter.FitMode.PreferredSize;
                    }
                    inner = kind;
                    break;
                }
            }
            foreach (var c in List(e, "children")) Element(c, rt, inner);
        }

        /// <summary>A grid cell big enough for its largest child.</summary>
        static Vector2 GridCell(List<Dictionary<string, object>> kids)
        {
            var cell = new Vector2(100f, 100f);
            if (kids.Count == 0) return cell;
            cell = Vector2.zero;
            foreach (var k in kids)
            {
                var place = Dict(k, "place");
                cell.x = Mathf.Max(cell.x, Num(Dict(place, "x"), "size", 100f));
                cell.y = Mathf.Max(cell.y, Num(Dict(place, "y"), "size", 100f));
            }
            return cell;
        }

        /// <summary>Moves a made control's parts onto our element and removes the made one.</summary>
        static void Adopt(GameObject made, RectTransform into)
        {
            foreach (var c in made.GetComponents<Component>())
            {
                if (c is Transform) continue;
                var copy = into.gameObject.AddComponent(c.GetType());
                EditorUtility.CopySerialized(c, copy);
            }
            while (made.transform.childCount > 0) made.transform.GetChild(0).SetParent(into, false);
            // References inside the copied control still point at the made object's children,
            // which are now ours.
            UnityEngine.Object.DestroyImmediate(made);
        }

        static DefaultControls.Resources Resources() => new DefaultControls.Resources
        {
            standard = RoundedSprite(),
            background = AssetDatabase.GetBuiltinExtraResource<Sprite>("UI/Skin/Background.psd"),
            knob = AssetDatabase.GetBuiltinExtraResource<Sprite>("UI/Skin/Knob.psd"),
            checkmark = AssetDatabase.GetBuiltinExtraResource<Sprite>("UI/Skin/Checkmark.psd"),
        };

        static Dictionary<string, object> Dict(Dictionary<string, object> d, string k) =>
            d != null && d.TryGetValue(k, out object v) && v is Dictionary<string, object> x ? x : new Dictionary<string, object>();

        static List<Dictionary<string, object>> List(Dictionary<string, object> d, string k) =>
            d != null && d.TryGetValue(k, out object v) && v is List<object> l ? l.OfType<Dictionary<string, object>>().ToList() : new List<Dictionary<string, object>>();

        static string Str(Dictionary<string, object> d, string k) => d != null && d.TryGetValue(k, out object v) && v is string s ? s : "";
        static bool Bool(Dictionary<string, object> d, string k) => d != null && d.TryGetValue(k, out object v) && v is bool b && b;
        static float Num(Dictionary<string, object> d, string k, float fallback) =>
            d != null && d.TryGetValue(k, out object v) && v is double n ? (float)n : fallback;

        static Vector2 Vec2(Dictionary<string, object> d, string k, Vector2 fallback) =>
            d.TryGetValue(k, out object v) && v is List<object> l && l.Count == 2 && l[0] is double a && l[1] is double b ? new Vector2((float)a, (float)b) : fallback;

        static Color Colour(Dictionary<string, object> d, string k, Color fallback)
        {
            if (!d.TryGetValue(k, out object v) || !(v is List<object> l) || l.Count != 4) return fallback;
            float c(int i) => l[i] is double x ? (float)x / 255f : 1f;
            return new Color(c(0), c(1), c(2), c(3));
        }
    }
}
