using System;
using System.Collections.Generic;
using UnityEditor;
using UnityEditor.UIElements;
using UnityEngine;
using UnityEngine.UIElements;

namespace TerraForge.EditorTools
{
    public enum TfButtonStyle { Normal, Primary, Quiet }
    public enum TfNotice { Info, Good, Warning, Problem }

    /// <summary>
    /// The building blocks of the TerraForge window, in TerraForge's calm style (docs/UI-RULES.md):
    /// one panel grey, one soft accent, 15 px text over 12.5 px hints, sections with an icon, a
    /// colour bar, a title and a summary. Colours and sizes are set here in C#, so the Unity check
    /// compiles all of them, and every piece takes the theme in use when the page is built.
    /// </summary>
    public static class TfUi
    {
        public const float BodySize = 13f;
        public const float SmallSize = 11.5f;
        public const float HeadingSize = 15f;
        public const float TitleSize = 19f;

        public static TfTheme.Palette Pal => TfTheme.Current;

        // ---------- small style helpers ----------

        public static void Pad(VisualElement e, float all) => Pad(e, all, all);

        public static void Pad(VisualElement e, float vertical, float horizontal)
        {
            e.style.paddingTop = vertical; e.style.paddingBottom = vertical;
            e.style.paddingLeft = horizontal; e.style.paddingRight = horizontal;
        }

        public static void Margin(VisualElement e, float top, float right, float bottom, float left)
        {
            e.style.marginTop = top; e.style.marginRight = right; e.style.marginBottom = bottom; e.style.marginLeft = left;
        }

        public static void Round(VisualElement e, float radius)
        {
            e.style.borderTopLeftRadius = radius; e.style.borderTopRightRadius = radius;
            e.style.borderBottomLeftRadius = radius; e.style.borderBottomRightRadius = radius;
        }

        public static void Border(VisualElement e, Color colour, float width = 1f)
        {
            e.style.borderTopColor = colour; e.style.borderBottomColor = colour;
            e.style.borderLeftColor = colour; e.style.borderRightColor = colour;
            e.style.borderTopWidth = width; e.style.borderBottomWidth = width;
            e.style.borderLeftWidth = width; e.style.borderRightWidth = width;
        }

        public static VisualElement Row(float gap = 8f)
        {
            var row = new VisualElement();
            row.style.flexDirection = FlexDirection.Row;
            row.style.alignItems = Align.Center;
            row.style.flexWrap = Wrap.Wrap;
            row.userData = gap;
            return row;
        }

        /// <summary>Adds children to a row with the row's gap between them.</summary>
        public static VisualElement Add(VisualElement row, params VisualElement[] items)
        {
            float gap = row.userData is float g ? g : 8f;
            foreach (var item in items)
            {
                if (item == null) continue;
                if (row.childCount > 0) item.style.marginLeft = gap;
                item.style.marginBottom = 4f;
                row.Add(item);
            }
            return row;
        }

        public static VisualElement Space(float height)
        {
            var s = new VisualElement();
            s.style.height = height;
            s.style.flexShrink = 0;
            return s;
        }

        public static VisualElement Grow()
        {
            var s = new VisualElement();
            s.style.flexGrow = 1;
            return s;
        }

        // ---------- text ----------

        public static Label Text(string text, float size = BodySize, Color? colour = null, bool bold = false, bool wrap = true)
        {
            var l = new Label(text);
            l.style.fontSize = size;
            l.style.color = colour ?? Pal.text;
            if (bold) l.style.unityFontStyleAndWeight = FontStyle.Bold;
            if (wrap) l.style.whiteSpace = WhiteSpace.Normal;
            l.style.marginLeft = 0; l.style.marginRight = 0;
            l.style.paddingLeft = 0; l.style.paddingRight = 0;
            return l;
        }

        public static Label Hint(string text) => Text(text, SmallSize, Pal.text2);

        public static Label Heading(string text)
        {
            var l = Text(text, HeadingSize, Pal.text, bold: true);
            Margin(l, 14, 0, 6, 0);
            return l;
        }

        // ---------- buttons ----------

        /// <summary>A button in the window's style. Primary is the one main action on a page; Quiet sits in lists.</summary>
        public static Button Button(string label, string tip, Action click, TfButtonStyle kind = TfButtonStyle.Normal, TfIcon? icon = null)
        {
            var p = Pal;
            var b = new Button(() => click?.Invoke()) { tooltip = tip };
            b.text = "";
            b.style.flexDirection = FlexDirection.Row;
            b.style.alignItems = Align.Center;
            b.style.justifyContent = Justify.Center;
            b.style.minHeight = kind == TfButtonStyle.Quiet ? 22f : 28f;
            Pad(b, 3, kind == TfButtonStyle.Quiet ? 8 : 12);
            Margin(b, 0, 0, 0, 0);
            Round(b, 5);
            Color fill = kind == TfButtonStyle.Primary ? p.accent : kind == TfButtonStyle.Quiet ? Color.clear : p.raised;
            Color hover = kind == TfButtonStyle.Primary ? Color.Lerp(p.accent, p.text, 0.15f) : p.hover;
            Color ink = kind == TfButtonStyle.Primary ? p.accentText : p.text;
            Border(b, kind == TfButtonStyle.Primary ? p.accent : p.border);
            b.style.backgroundColor = fill;
            if (icon.HasValue)
            {
                var i = new TfIconElement(icon.Value, ink, 14f);
                i.style.marginRight = 6f;
                b.Add(i);
            }
            var text = Text(label, BodySize, ink, bold: kind == TfButtonStyle.Primary, wrap: false);
            text.pickingMode = PickingMode.Ignore;
            b.Add(text);
            b.RegisterCallback<PointerEnterEvent>(_ => { if (b.enabledInHierarchy) b.style.backgroundColor = hover; });
            b.RegisterCallback<PointerLeaveEvent>(_ => b.style.backgroundColor = fill);
            return b;
        }

        /// <summary>Changes a button's words (the label inside it).</summary>
        public static void SetLabel(Button b, string label)
        {
            var l = b.Q<Label>();
            if (l != null) l.text = label;
        }

        // ---------- boxes ----------

        /// <summary>A raised box for one group of things.</summary>
        public static VisualElement Card()
        {
            var p = Pal;
            var c = new VisualElement();
            c.style.backgroundColor = p.raised;
            Border(c, p.border);
            Round(c, 6);
            Pad(c, 10, 12);
            c.style.marginBottom = 8f;
            return c;
        }

        /// <summary>A line of news with a colour bar and a word (never the colour alone).</summary>
        public static VisualElement Notice(string text, TfNotice kind = TfNotice.Info, VisualElement action = null)
        {
            var p = Pal;
            Color colour = kind == TfNotice.Problem ? p.error : kind == TfNotice.Warning ? p.warning : kind == TfNotice.Good ? p.good : p.accent;
            string word = kind == TfNotice.Problem ? "Problem" : kind == TfNotice.Warning ? "Check" : kind == TfNotice.Good ? "Ready" : "Note";
            var box = new VisualElement();
            box.style.flexDirection = FlexDirection.Row;
            box.style.alignItems = Align.Center;
            box.style.backgroundColor = new Color(colour.r, colour.g, colour.b, p.dark ? 0.12f : 0.14f);
            box.style.borderLeftColor = colour;
            box.style.borderLeftWidth = 4f;
            Round(box, 4);
            Pad(box, 8, 10);
            box.style.marginBottom = 8f;
            var col = new VisualElement { style = { flexGrow = 1, flexShrink = 1 } };
            col.Add(Text(word, SmallSize, colour, bold: true));
            col.Add(Text(text, BodySize, p.text));
            box.Add(col);
            if (action != null)
            {
                action.style.marginLeft = 10f;
                action.style.flexShrink = 0;
                box.Add(action);
            }
            return box;
        }

        /// <summary>One row of a check list: a tick, cross or circle with its word, a title, a detail and an optional fix button.</summary>
        public static VisualElement CheckRow(bool ok, bool optional, string title, string detail, VisualElement fix = null)
        {
            var p = Pal;
            var row = new VisualElement();
            row.style.flexDirection = FlexDirection.Row;
            row.style.alignItems = Align.Center;
            Pad(row, 6, 0);
            Color colour = ok ? p.good : optional ? p.text2 : p.error;
            var mark = new TfIconElement(ok ? TfIcon.Tick : optional ? TfIcon.Circle : TfIcon.Cross, colour, 16f);
            mark.tooltip = ok ? "Done" : optional ? "Optional" : "Needs fixing";
            mark.pickingMode = PickingMode.Position;
            mark.style.marginRight = 10f;
            row.Add(mark);
            var col = new VisualElement { style = { flexGrow = 1, flexShrink = 1 } };
            col.Add(Text(title, BodySize, p.text, bold: true));
            col.Add(Hint((ok ? "" : optional ? "Optional. " : "Not yet. ") + detail));
            row.Add(col);
            if (!ok && fix != null)
            {
                fix.style.marginLeft = 10f;
                fix.style.flexShrink = 0;
                row.Add(fix);
            }
            return row;
        }

        /// <summary>A big button for a job: an icon, a title and one line under it.</summary>
        public static VisualElement JobTile(TfIcon icon, TfKind kind, string title, string detail, Action click)
        {
            var p = Pal;
            var b = new Button(() => click?.Invoke()) { tooltip = detail, text = "" };
            b.style.flexDirection = FlexDirection.Row;
            b.style.alignItems = Align.Center;
            b.style.backgroundColor = p.raised;
            Border(b, p.border);
            Round(b, 6);
            Pad(b, 8, 10);
            Margin(b, 0, 6, 6, 0);
            b.style.width = new Length(48, LengthUnit.Percent);
            b.style.flexGrow = 1;
            b.style.minWidth = 200f;
            b.style.justifyContent = Justify.FlexStart;
            var bar = new VisualElement();
            bar.style.width = 4f; bar.style.alignSelf = Align.Stretch;
            bar.style.backgroundColor = TfTheme.KindColour(kind, p.dark);
            Round(bar, 2);
            bar.style.marginRight = 10f;
            b.Add(bar);
            var i = new TfIconElement(icon, TfTheme.KindColour(kind, p.dark), 20f);
            i.style.marginRight = 10f;
            b.Add(i);
            var col = new VisualElement { style = { flexShrink = 1 } };
            col.pickingMode = PickingMode.Ignore;
            var t = Text(title, BodySize, p.text, bold: true);
            t.pickingMode = PickingMode.Ignore;
            var d = Hint(detail);
            d.pickingMode = PickingMode.Ignore;
            col.Add(t);
            col.Add(d);
            b.Add(col);
            b.RegisterCallback<PointerEnterEvent>(_ => b.style.backgroundColor = p.hover);
            b.RegisterCallback<PointerLeaveEvent>(_ => b.style.backgroundColor = p.raised);
            return b;
        }

        // ---------- fields ----------

        static void TintLabel(VisualElement field, string tip)
        {
            field.tooltip = tip;
            var label = field.Q<Label>(className: "unity-base-field__label");
            if (label != null)
            {
                label.style.color = Pal.text;
                label.style.minWidth = 170f;
                label.tooltip = tip;
            }
            field.style.marginLeft = 0; field.style.marginRight = 0;
            field.style.marginBottom = 4f;
        }

        /// <summary>A slider with a number box, bound to a property so Undo and saving work by themselves.</summary>
        public static Slider Slider(SerializedProperty prop, string label, string tip, float min, float max, Action changed = null)
        {
            var s = new Slider(label, min, max) { showInputField = true };
            s.BindProperty(prop);
            TintLabel(s, tip);
            if (changed != null) s.RegisterValueChangedCallback(_ => changed());
            return s;
        }

        /// <summary>A slider for a plain value (not a saved property).</summary>
        public static Slider Slider(string label, string tip, float min, float max, float value, Action<float> changed)
        {
            var s = new Slider(label, min, max) { showInputField = true, value = value };
            TintLabel(s, tip);
            s.RegisterValueChangedCallback(e => changed(e.newValue));
            return s;
        }

        /// <summary>A whole-number slider for a plain value (not a saved property).</summary>
        public static SliderInt SliderInt(string label, string tip, int min, int max, int value, Action<int> changed)
        {
            var s = new SliderInt(label, min, max) { showInputField = true, value = value };
            TintLabel(s, tip);
            s.RegisterValueChangedCallback(e => changed(e.newValue));
            return s;
        }

        /// <summary>A whole-number slider bound to a property.</summary>
        public static SliderInt SliderInt(SerializedProperty prop, string label, string tip, int min, int max)
        {
            var s = new SliderInt(label, min, max) { showInputField = true };
            s.BindProperty(prop);
            TintLabel(s, tip);
            return s;
        }

        public static Toggle Toggle(SerializedProperty prop, string label, string tip, Action changed = null)
        {
            var t = new Toggle(label);
            t.BindProperty(prop);
            TintLabel(t, tip);
            if (changed != null) t.RegisterValueChangedCallback(_ => changed());
            return t;
        }

        public static Toggle Toggle(string label, string tip, bool value, Action<bool> changed)
        {
            var t = new Toggle(label) { value = value };
            TintLabel(t, tip);
            t.RegisterValueChangedCallback(e => changed(e.newValue));
            return t;
        }

        public static PopupField<string> Choice(string label, string tip, List<string> choices, int index, Action<int> changed)
        {
            var f = new PopupField<string>(label, choices, Mathf.Clamp(index, 0, Mathf.Max(0, choices.Count - 1)));
            TintLabel(f, tip);
            f.RegisterValueChangedCallback(_ => changed(f.index));
            return f;
        }

        public static ObjectField Object<T>(string label, string tip, T value, Action<T> changed) where T : UnityEngine.Object
        {
            var f = new ObjectField(label) { objectType = typeof(T), allowSceneObjects = false, value = value };
            TintLabel(f, tip);
            f.RegisterValueChangedCallback(e => changed(e.newValue as T));
            return f;
        }

        /// <summary>Old IMGUI controls inside the new window, for pages not yet rebuilt.</summary>
        public static IMGUIContainer Imgui(Action draw)
        {
            var c = new IMGUIContainer(draw);
            c.style.marginBottom = 4f;
            return c;
        }
    }

    /// <summary>
    /// A section, as in TerraForge's Inspector: a 4 px colour bar, the kind's icon, a title over a
    /// summary that says the current state, and its settings below when open. Only one section of
    /// a group is open at a time, and it stays open when you come back (kept in EditorPrefs).
    /// </summary>
    public class TfSection : VisualElement
    {
        static readonly Dictionary<string, List<TfSection>> Groups = new Dictionary<string, List<TfSection>>();

        readonly string group, key;
        readonly Func<string> summary;
        readonly Label summaryLabel;
        readonly TfIconElement chevron;
        readonly VisualElement header;
        public readonly VisualElement Body;

        public TfSection(string group, string key, TfKind kind, string title, Func<string> summary, bool firstOpen = false)
        {
            this.group = group;
            this.key = key;
            this.summary = summary;
            var p = TfUi.Pal;
            Color colour = TfTheme.KindColour(kind, p.dark);

            style.backgroundColor = p.raised;
            TfUi.Border(this, p.border);
            TfUi.Round(this, 6);
            style.marginBottom = 6f;
            style.overflow = Overflow.Hidden;

            header = new VisualElement();
            header.style.flexDirection = FlexDirection.Row;
            header.style.alignItems = Align.Center;
            header.style.minHeight = 46f;
            header.tooltip = TfTheme.Word(kind) + ": " + title + ". Click to open or close.";
            var bar = new VisualElement();
            bar.style.width = 4f;
            bar.style.alignSelf = Align.Stretch;
            bar.style.backgroundColor = colour;
            header.Add(bar);
            var icon = new TfIconElement(TfIconElement.ForKind(kind), colour, 18f);
            TfUi.Margin(icon, 0, 10, 0, 10);
            header.Add(icon);
            var col = new VisualElement { style = { flexGrow = 1, flexShrink = 1 } };
            TfUi.Pad(col, 6, 0);
            col.Add(TfUi.Text(title, 14f, p.text, bold: true, wrap: false));
            summaryLabel = TfUi.Hint("");
            col.Add(summaryLabel);
            header.Add(col);
            chevron = new TfIconElement(TfIcon.Arrow, p.text2, 12f);
            TfUi.Margin(chevron, 0, 12, 0, 6);
            header.Add(chevron);
            header.RegisterCallback<PointerEnterEvent>(_ => header.style.backgroundColor = p.hover);
            header.RegisterCallback<PointerLeaveEvent>(_ => header.style.backgroundColor = Color.clear);
            header.RegisterCallback<ClickEvent>(_ => Toggle());
            Add(header);

            Body = new VisualElement();
            TfUi.Pad(Body, 8, 14);
            Body.style.borderTopColor = p.border;
            Body.style.borderTopWidth = 1f;
            Add(Body);

            if (!Groups.TryGetValue(group, out var list)) Groups[group] = list = new List<TfSection>();
            list.RemoveAll(s => s.panel == null && s.group == group && s.key == key);
            list.Add(this);
            if (string.IsNullOrEmpty(EditorPrefs.GetString(PrefKey, "")) && firstOpen)
                EditorPrefs.SetString(PrefKey, key);
            RegisterCallback<DetachFromPanelEvent>(_ => list.Remove(this));
            Show(IsOpen);
            Refresh();
        }

        string PrefKey => "TerraForge.Section." + group;
        bool IsOpen => EditorPrefs.GetString(PrefKey, "") == key;

        void Toggle()
        {
            bool open = !IsOpen;
            EditorPrefs.SetString(PrefKey, open ? key : "");
            if (Groups.TryGetValue(group, out var list))
                foreach (var s in list) s.Show(s.IsOpen);
        }

        void Show(bool open)
        {
            Body.style.display = open ? DisplayStyle.Flex : DisplayStyle.None;
            chevron.style.rotate = new Rotate(new Angle(open ? 90f : 0f, AngleUnit.Degree));
        }

        /// <summary>Reads the summary again (call after a setting changes).</summary>
        public void Refresh()
        {
            if (summary != null) summaryLabel.text = summary();
        }
    }
}
