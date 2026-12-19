using System;
using System.Collections.Generic;
using System.Globalization;
using System.Text;
using TMPro;
using UnityEngine;
using UnityEngine.Events;
using UnityEngine.UI;

namespace TerraForge
{
    /// <summary>
    /// The root of the game UI built from TerraForge's Menus and HUD (screens.json). Every screen is
    /// a Canvas under it. Buttons tell it when they are pressed, and it does their built-in actions;
    /// call <see cref="SetValue"/> to update fill-ins like "Score: {Score}", bars, sliders and toggles.
    /// </summary>
    public class TerraForgeUiEvents : MonoBehaviour
    {
        [Serializable] public class NameEvent : UnityEvent<string> { }
        [Serializable] public class ValueEvent : UnityEvent<string, float> { }

        [Tooltip("A button was pressed: its name, as TerraForge's When a button is pressed box has it.")]
        public NameEvent onButtonPressed = new NameEvent();
        [Tooltip("A button's Send message action.")]
        public NameEvent onMessage = new NameEvent();
        [Tooltip("A slider, toggle or Set a value action set a value.")]
        public ValueEvent onValueSet = new ValueEvent();

        readonly Dictionary<string, float> values = new Dictionary<string, float>();

        static string Key(string name) => (name ?? "").Trim().ToLowerInvariant();

        /// <summary>The value a screen shows for this name; 0 if nothing set it.</summary>
        public float GetValue(string name) => values.TryGetValue(Key(name), out float v) ? v : 0f;

        public bool HasValue(string name) => values.ContainsKey(Key(name));

        /// <summary>Sets a value and updates every fill-in, bar, slider and toggle that shows it.</summary>
        public void SetValue(string name, float value)
        {
            values[Key(name)] = value;
            Refresh();
        }

        /// <summary>Shows the screen with this name (a child of this object).</summary>
        public void ShowScreen(string screen)
        {
            var t = Find(screen);
            if (t != null)
            {
                t.gameObject.SetActive(true);
                t.SetAsLastSibling();
            }
        }

        public void HideScreen(string screen)
        {
            var t = Find(screen);
            if (t != null) t.gameObject.SetActive(false);
        }

        Transform Find(string screen)
        {
            foreach (Transform t in transform)
                if (string.Equals(t.name, (screen ?? "").Trim(), StringComparison.OrdinalIgnoreCase)) return t;
            return null;
        }

        void Start() => Refresh();

        internal void Set(string name, float value, bool tell)
        {
            if (string.IsNullOrWhiteSpace(name)) return;
            values[Key(name)] = value;
            if (tell) onValueSet.Invoke(name.Trim(), value);
            Refresh();
        }

        internal void Pressed(TerraForgeUiButton button)
        {
            onButtonPressed.Invoke(button.name);
            foreach (var a in button.Actions())
            {
                switch (a.kind)
                {
                    case "show_screen": ShowScreen(a.name); break;
                    case "hide_screen":
                        if (string.IsNullOrWhiteSpace(a.name))
                        {
                            var screen = button.GetComponentInParent<TerraForgeUiScreen>(true);
                            if (screen != null) screen.gameObject.SetActive(false);
                        }
                        else HideScreen(a.name);
                        break;
                    case "send_message": onMessage.Invoke(a.name); break;
                    case "set_value": Set(a.name, a.to, true); break;
                    case "stop_play":
#if UNITY_EDITOR
                        UnityEditor.EditorApplication.isPlaying = false;
#else
                        Application.Quit();
#endif
                        break;
                }
            }
        }

        /// <summary>Puts every value into the elements that show it.</summary>
        public void Refresh()
        {
            foreach (var b in GetComponentsInChildren<TerraForgeUiBinding>(true)) b.Show(this);
        }

        /// <summary>The text with each {Name} replaced by its value, as TerraForge shows it.</summary>
        public string Fill(string text) => FillWith(text, GetValue);

        /// <summary>The text with each {Name} replaced by <paramref name="value"/>'s number for it.</summary>
        public static string FillWith(string text, Func<string, float> value)
        {
            if (string.IsNullOrEmpty(text)) return text ?? "";
            var sb = new StringBuilder();
            int i = 0;
            while (i < text.Length)
            {
                char c = text[i];
                if (c == '{' && i + 1 < text.Length && text[i + 1] == '{') { sb.Append('{'); i += 2; continue; }
                if (c == '}' && i + 1 < text.Length && text[i + 1] == '}') { sb.Append('}'); i += 2; continue; }
                int end = c == '{' ? text.IndexOf('}', i + 1) : -1;
                if (end > i + 1 && text.IndexOf('{', i + 1, end - i - 1) < 0)
                {
                    sb.Append(Number(value(text.Substring(i + 1, end - i - 1).Trim())));
                    i = end + 1;
                    continue;
                }
                sb.Append(c);
                i++;
            }
            return sb.ToString();
        }

        public static string Number(float v)
        {
            if (float.IsNaN(v) || float.IsInfinity(v)) return "0";
            double r = Math.Round(v * 100.0) / 100.0;
            return r == Math.Floor(r) ? ((long)r).ToString(CultureInfo.InvariantCulture) : r.ToString("0.##", CultureInfo.InvariantCulture);
        }
    }

    /// <summary>One screen. A screen that pauses the game stops time while it is up.</summary>
    public class TerraForgeUiScreen : MonoBehaviour
    {
        public bool pausesGame;
        static int pausing;

        void OnEnable()
        {
            if (!pausesGame) return;
            pausing++;
            Time.timeScale = 0f;
        }

        void OnDisable()
        {
            if (!pausesGame) return;
            pausing = Mathf.Max(0, pausing - 1);
            if (pausing == 0) Time.timeScale = 1f;
        }
    }

    /// <summary>A button made by TerraForge, with its built-in actions.</summary>
    [RequireComponent(typeof(Button))]
    public class TerraForgeUiButton : MonoBehaviour
    {
        /// <summary>The actions as TerraForge saves them (JSON).</summary>
        [TextArea] public string actionsJson = "[]";

        public struct Act { public string kind; public string name; public float to; }

        void Awake()
        {
            GetComponent<Button>().onClick.AddListener(() =>
            {
                var root = GetComponentInParent<TerraForgeUiEvents>(true);
                if (root != null) root.Pressed(this);
            });
        }

        /// <summary>Reads the actions: [{"do":"show_screen","screen":"Pause"}, ...].</summary>
        public List<Act> Actions()
        {
            var list = new List<Act>();
            foreach (var obj in Objects(actionsJson ?? ""))
            {
                var a = new Act { kind = Field(obj, "do") };
                a.name = Field(obj, "screen") ?? Field(obj, "message") ?? Field(obj, "value") ?? "";
                if (float.TryParse(Field(obj, "to"), NumberStyles.Float, CultureInfo.InvariantCulture, out float to)) a.to = to;
                if (a.kind != null) list.Add(a);
            }
            return list;
        }

        static IEnumerable<string> Objects(string json)
        {
            int depth = 0, start = -1;
            bool inString = false;
            for (int i = 0; i < json.Length; i++)
            {
                char c = json[i];
                if (inString) { if (c == '\\') i++; else if (c == '"') inString = false; continue; }
                if (c == '"') inString = true;
                else if (c == '{') { if (depth++ == 0) start = i; }
                else if (c == '}' && --depth == 0 && start >= 0) yield return json.Substring(start, i - start + 1);
            }
        }

        static string Field(string obj, string key)
        {
            string marker = "\"" + key + "\"";
            int i = obj.IndexOf(marker, StringComparison.Ordinal);
            if (i < 0) return null;
            i += marker.Length;
            while (i < obj.Length && (obj[i] == ' ' || obj[i] == ':')) i++;
            if (i < obj.Length && obj[i] == '"')
            {
                var sb = new StringBuilder();
                for (i++; i < obj.Length && obj[i] != '"'; i++)
                {
                    if (obj[i] == '\\' && i + 1 < obj.Length) i++;
                    sb.Append(obj[i]);
                }
                return sb.ToString();
            }
            int end = i;
            while (end < obj.Length && obj[end] != ',' && obj[end] != '}') end++;
            return obj.Substring(i, end - i).Trim();
        }
    }

    /// <summary>Shows a value: a fill-in in text, a bar, a slider or a toggle.</summary>
    public class TerraForgeUiBinding : MonoBehaviour
    {
        [Tooltip("Text with fill-ins such as Score: {Score}. Empty for bars, sliders and toggles.")]
        public string template;
        [Tooltip("The value a bar, slider or toggle shows and sets.")]
        public string valueName;
        [Tooltip("For a bar: the value that fills it.")]
        public float max = 100f;

        bool listening;

        void Awake()
        {
            var root = GetComponentInParent<TerraForgeUiEvents>(true);
            if (root == null || listening) return;
            listening = true;
            if (TryGetComponent(out Slider slider))
                slider.onValueChanged.AddListener(v => root.Set(valueName, v, true));
            if (TryGetComponent(out Toggle toggle))
                toggle.onValueChanged.AddListener(on => root.Set(valueName, on ? 1f : 0f, true));
        }

        internal void Show(TerraForgeUiEvents root)
        {
            if (!string.IsNullOrEmpty(template) && TryGetComponent(out TMP_Text text))
                text.text = root.Fill(template);
            if (string.IsNullOrWhiteSpace(valueName) || !root.HasValue(valueName)) return;
            float v = root.GetValue(valueName);
            if (TryGetComponent(out Slider slider)) slider.SetValueWithoutNotify(v);
            else if (TryGetComponent(out Toggle toggle)) toggle.SetIsOnWithoutNotify(v > 0.5f);
            else if (TryGetComponent(out Image bar) && bar.type == Image.Type.Filled)
                bar.fillAmount = Mathf.Abs(max) > 1e-6f ? Mathf.Clamp01(v / max) : 0f;
        }
    }

    /// <summary>Gives a TextMeshPro text its dark outline when the game starts, as TerraForge draws it.</summary>
    [RequireComponent(typeof(TMP_Text))]
    public class TerraForgeUiOutline : MonoBehaviour
    {
        [Range(0f, 1f)] public float width = 0.2f;
        public Color colour = new Color(0f, 0f, 0f, 0.85f);

        void Awake()
        {
            var t = GetComponent<TMP_Text>();
            t.outlineWidth = width;
            t.outlineColor = colour;
        }
    }
}
