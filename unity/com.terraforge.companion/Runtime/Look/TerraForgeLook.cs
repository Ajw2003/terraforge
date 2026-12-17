using UnityEngine;

namespace TerraForge.Look
{
    /// <summary>
    /// Runs TerraForge's scene look (Ink on paper, Soft toon, Watercolour ...) in a Unity scene.
    /// Every frame, edit mode too, it sets the global shader values that TerraForge's ground, plant and
    /// Look Lit shaders read for light bands and colours. Outlines, hatching, paper and grain are drawn
    /// over the picture by the TerraForge Look renderer feature: add it to your URP Renderer once.
    /// Put one in a scene. With none, or with it switched off, the scene draws as it is.
    /// Shared notes: export-notes.md, "Painted and stylised looks".
    /// </summary>
    [ExecuteAlways]
    [DisallowMultipleComponent]
    [AddComponentMenu("TerraForge/TerraForge Look")]
    public class TerraForgeLook : MonoBehaviour
    {
        [Tooltip("The look, the same as look.json from TerraForge (File, Export look for Unity). " +
                 "Pick a ready-made look from this component's menu (the three dots).")]
        public LookSettings settings = LookPresets.Settings(LookPreset.InkOnPaper);

        [Tooltip("Show the scene without the look, to compare (Before in TerraForge).")]
        public bool showBefore;

        /// <summary>The look that is running, if any. The renderer feature reads it.</summary>
        public static TerraForgeLook Active { get; private set; }

        /// <summary>The settings drawn now: none while showing the scene before the look.</summary>
        public LookSettings Shown => showBefore || !isActiveAndEnabled ? null : settings;

        /// <summary>True when the look pass should draw over the picture.</summary>
        public static bool NeedsPass => Active != null && Active.Shown != null && Active.Shown.NeedsOverlay;

        internal static readonly string[] Names =
        {
            "tf_look_a", "tf_look_shadow", "tf_look_light", "tf_look_ink",
            "tf_look_hatch", "tf_look_paper", "tf_look_grain", "tf_look_frame",
        };

        static readonly int[] Ids = System.Array.ConvertAll(Names, Shader.PropertyToID);

        void OnEnable()
        {
            Active = this;
            Apply();
        }

        void OnDisable()
        {
            if (Active == this) Active = null;
            SetGlobals(Off.Uniforms());
        }

        void OnValidate() => Apply();

        void Update() => Apply();

        static readonly LookSettings Off = LookPresets.Settings(LookPreset.Natural);

        /// <summary>Pass the look to shaders now.</summary>
        public void Apply()
        {
            if (settings == null) settings = LookPresets.Settings(LookPreset.Natural);
            if (Active != null && Active != this && Active.isActiveAndEnabled) return;
            SetGlobals((Shown ?? Off).Uniforms());
        }

        static void SetGlobals(Vector4[] values)
        {
            for (int i = 0; i < values.Length; i++) Shader.SetGlobalVector(Ids[i], values[i]);
        }

        /// <summary>Use one of TerraForge's ready-made looks.</summary>
        public void UsePreset(LookPreset preset)
        {
            settings = LookPresets.Settings(preset);
            Apply();
        }

        /// <summary>Read look.json text from TerraForge into the settings and apply it.</summary>
        public void LoadJson(string json)
        {
            settings = LookSettings.FromJson(json);
            Apply();
        }

        /// <summary>The settings as look.json text.</summary>
        public string ToJson() => settings.ToJson();

        [ContextMenu("Look/Natural")] void UseNatural() => Use(LookPreset.Natural);
        [ContextMenu("Look/Ink on paper")] void UseInkOnPaper() => Use(LookPreset.InkOnPaper);
        [ContextMenu("Look/Soft toon")] void UseSoftToon() => Use(LookPreset.SoftToon);
        [ContextMenu("Look/Watercolour")] void UseWatercolour() => Use(LookPreset.Watercolour);
        [ContextMenu("Look/Flat and golden")] void UseFlatAndGolden() => Use(LookPreset.FlatAndGolden);
        [ContextMenu("Look/Bold cartoon")] void UseBoldCartoon() => Use(LookPreset.BoldCartoon);

        void Use(LookPreset preset)
        {
#if UNITY_EDITOR
            UnityEditor.Undo.RecordObject(this, "Look: " + LookPresets.Label(preset));
#endif
            UsePreset(preset);
        }

#if UNITY_EDITOR
        [ContextMenu("Load look.json from TerraForge...")]
        void LoadFile()
        {
            string path = UnityEditor.EditorUtility.OpenFilePanel("Load a TerraForge look", "", "json");
            if (string.IsNullOrEmpty(path)) return;
            UnityEditor.Undo.RecordObject(this, "Load look.json");
            LoadJson(System.IO.File.ReadAllText(path));
        }
#endif
    }
}
