using UnityEditor;
using UnityEngine;

namespace TerraForge.EditorTools
{
    /// <summary>Which colours the TerraForge window uses. Follow Unity picks Calm dark or Calm light from Unity's skin.</summary>
    public enum TfThemeChoice { FollowUnity, CalmDark, CalmLight, HighContrast }

    /// <summary>The section kinds of TerraForge's Inspector (apps/terraforge/src/ui_kit.rs): each has an icon and a colour that mean the same thing everywhere.</summary>
    public enum TfKind { Start, Play, Parts, Amount, Shape, Motion, Look, World, Links, Files, More }

    /// <summary>
    /// TerraForge's three colour themes (docs/UI-RULES.md, apps/terraforge/src/theme.rs), for the
    /// Unity window. Unity's own fields keep Unity's skin, so by default the theme follows it.
    /// </summary>
    public static class TfTheme
    {
        public struct Palette
        {
            public bool dark;
            public Color background, panel, raised, hover, border, text, text2, accent, accentText, accentSoft, good, warning, error;
        }

        static Color Hex(string hex) => ColorUtility.TryParseHtmlString("#" + hex, out var c) ? c : Color.magenta;

        public static TfThemeChoice Choice
        {
            get => (TfThemeChoice)EditorPrefs.GetInt("TerraForge.Theme", 0);
            set => EditorPrefs.SetInt("TerraForge.Theme", (int)value);
        }

        public static string Label(TfThemeChoice t)
        {
            switch (t)
            {
                case TfThemeChoice.CalmDark: return "Calm dark";
                case TfThemeChoice.CalmLight: return "Calm light";
                case TfThemeChoice.HighContrast: return "High contrast";
                default: return "Follow Unity";
            }
        }

        /// <summary>The colours in use now.</summary>
        public static Palette Current
        {
            get
            {
                var choice = Choice;
                if (choice == TfThemeChoice.FollowUnity)
                    choice = EditorGUIUtility.isProSkin ? TfThemeChoice.CalmDark : TfThemeChoice.CalmLight;
                switch (choice)
                {
                    case TfThemeChoice.CalmLight: return CalmLight;
                    case TfThemeChoice.HighContrast: return HighContrast;
                    default: return CalmDark;
                }
            }
        }

        static readonly Palette CalmDark = new Palette
        {
            dark = true,
            background = Hex("1E2126"), panel = Hex("262A30"), raised = Hex("2E333A"), hover = Hex("343A42"),
            border = Hex("3A4048"), text = Hex("E6E8EB"), text2 = Hex("A9B0B8"),
            accent = Hex("6FA8DC"), accentText = Hex("1E2126"), accentSoft = new Color(0.435f, 0.659f, 0.863f, 0.18f),
            good = Hex("7FC48A"), warning = Hex("E0B96A"), error = Hex("E07A7A"),
        };

        static readonly Palette CalmLight = new Palette
        {
            dark = false,
            background = Hex("E4E1DA"), panel = Hex("EEECE7"), raised = Hex("F7F5F1"), hover = Hex("E2DFD8"),
            border = Hex("CFCAC1"), text = Hex("282828"), text2 = Hex("5C6066"),
            accent = Hex("2F6F7A"), accentText = Hex("FFFFFF"), accentSoft = new Color(0.588f, 0.769f, 0.8f, 0.45f),
            good = Hex("3F8A4E"), warning = Hex("9A6A12"), error = Hex("B04848"),
        };

        static readonly Palette HighContrast = new Palette
        {
            dark = true,
            background = Hex("000000"), panel = Hex("000000"), raised = Hex("141414"), hover = Hex("3C3C3C"),
            border = Hex("FFFFFF"), text = Hex("FFFFFF"), text2 = Hex("E6E6E6"),
            accent = Hex("FFD200"), accentText = Hex("000000"), accentSoft = new Color(1f, 0.82f, 0f, 0.25f),
            good = Hex("7CFF8A"), warning = Hex("FFD200"), error = Hex("FF7B7B"),
        };

        /// <summary>The word shown with a section's colour, so the colour never stands alone.</summary>
        public static string Word(TfKind kind)
        {
            switch (kind)
            {
                case TfKind.Start: return "Quick start";
                case TfKind.Play: return "Play and preview";
                case TfKind.Parts: return "Parts";
                case TfKind.Amount: return "When and how many";
                case TfKind.Shape: return "Place and shape";
                case TfKind.Motion: return "Movement";
                case TfKind.Look: return "Look";
                case TfKind.World: return "Surroundings";
                case TfKind.Links: return "Links";
                case TfKind.Files: return "Files";
                default: return "More settings";
            }
        }

        /// <summary>The section colour, the same as the app's, picked to read on dark or light panels.</summary>
        public static Color KindColour(TfKind kind, bool dark)
        {
            string d, l;
            switch (kind)
            {
                case TfKind.Start: d = "6FA8DC"; l = "2F6FA8"; break;
                case TfKind.Play: d = "6CC3B5"; l = "237A6E"; break;
                case TfKind.Parts: d = "C9B48C"; l = "7A633C"; break;
                case TfKind.Amount: d = "9CCB7A"; l = "4C7A2C"; break;
                case TfKind.Shape: d = "93A8EA"; l = "3D55A8"; break;
                case TfKind.Motion: d = "E39B6B"; l = "A65A25"; break;
                case TfKind.Look: d = "C79BE0"; l = "7A3F9E"; break;
                case TfKind.World: d = "6FC9E3"; l = "1F7894"; break;
                case TfKind.Links: d = "E08FA8"; l = "A33A5C"; break;
                case TfKind.Files: d = "A9B0B8"; l = "555C64"; break;
                default: d = "8C949C"; l = "6A7078"; break;
            }
            return Hex(dark ? d : l);
        }

        public static Color KindColour(TfKind kind) => KindColour(kind, Current.dark);
    }
}
