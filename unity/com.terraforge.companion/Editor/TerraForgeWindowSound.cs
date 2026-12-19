using System.IO;
using System.Linq;
using TerraForge.Weather;
using UnityEditor;
using UnityEngine;
using UnityEngine.UIElements;

namespace TerraForge.EditorTools
{
    /// <summary>
    /// The Sound page: bring in TerraForge's sound.json (placed sounds and the weather's sound),
    /// see what is in the scene, and how it works.
    /// </summary>
    public partial class TerraForgeWindow
    {
        DefaultAsset soundFolderAsset;
        string soundFolderOutside = "";
        SoundPlan soundPlan;

        string SoundSignature() => string.Join("|", soundFolderAsset != null, soundFolderOutside, soundPlan != null,
            TerraForgeFind.All<TerraForgeSound>().Length, TerraForgeFind.All<TerraForgeWeatherSound>().Length,
            TerraForgeWeather.Active != null);

        VisualElement SoundPage()
        {
            var page = new VisualElement();
            var placed = TerraForgeFind.All<TerraForgeSound>();
            var weatherSounds = TerraForgeFind.All<TerraForgeWeatherSound>();
            bool empty = placed.Length == 0 && weatherSounds.Length == 0;

            // Bring in sound.json.
            string folder = soundFolderAsset != null ? AssetDatabase.GetAssetPath(soundFolderAsset) : soundFolderOutside;
            var import = new TfSection("sound", "import", TfKind.Files, empty ? "Bring in sound" : "Bring in more sound",
                () => string.IsNullOrEmpty(folder) ? "Pick the folder that holds sound.json" : Path.GetFileName(folder), empty);
            var body = import.Body;
            body.Add(TfUi.Hint("1. In TerraForge, use File > Export sound for Unity. 2. Pick the folder it made (it holds sound.json and a sounds folder). 3. Check what it will make. 4. Import it. "
                + "A TerraForge scene import brings its sound in by itself."));
            body.Add(TfUi.Space(4));
            body.Add(FolderPicker("Sound folder", "The folder TerraForge exported, holding sound.json. Sound files outside Assets are copied into " + SoundImporter.SoundsFolder + ".",
                soundFolderAsset, soundFolderOutside, "TerraForge sound folder",
                a => { soundFolderAsset = a; soundFolderOutside = ""; soundPlan = null; },
                s => { soundFolderOutside = s; soundFolderAsset = null; soundPlan = null; }));
            if (!string.IsNullOrEmpty(folder))
            {
                body.Add(Wide(TfUi.Button("Check what this will make", "Reads sound.json and lists the sounds the import will add. Changes nothing.", () =>
                {
                    soundPlan = SoundImporter.Plan(folder);
                    RebuildPage();
                }, soundPlan == null ? TfButtonStyle.Primary : TfButtonStyle.Normal, TfIcon.Search)));
                if (soundPlan != null)
                {
                    body.Add(PlanBox(soundPlan.willMake, soundPlan.problems,
                        soundPlan.replaces != null ? "This replaces the sounds an earlier import of this sound.json made. Changes you made to them in Unity are lost." : null,
                        "You can undo this with Ctrl+Z."));
                    var go = Wide(TfUi.Button(soundPlan.replaces != null ? "Replace with this sound" : "Import the sound",
                        "Makes a TerraForge Sounds object with one child per placed sound and one for the weather's sound.", () =>
                        {
                            var scene = CurrentScene();
                            var made = SoundImporter.Import(soundPlan, scene != null ? scene.transform : null);
                            status = $"Imported {made.GetComponentsInChildren<TerraForgeSound>().Length} placed sounds and the weather's sound. You can undo this.";
                            soundPlan = null;
                            RebuildPage();
                        }, TfButtonStyle.Primary, TfIcon.Import));
                    go.SetEnabled(soundPlan.CanImport);
                    body.Add(go);
                }
            }
            page.Add(import);

            // What is in the scene.
            if (!empty)
            {
                var inScene = new TfSection("sound", "scene", TfKind.Parts, "Sounds in this scene",
                    () => $"{placed.Length} placed sounds, {weatherSounds.Length} weather sound{(weatherSounds.Length == 1 ? "" : "s")}", true);
                foreach (var s in placed.OrderBy(s => s.name))
                {
                    var sound = s;
                    inScene.Body.Add(ListRow($"{sound.name}: full within {sound.near:0.#} m, silent past {sound.far:0.#} m{(sound.loop ? ", loops" : "")}",
                        "Selects it, so the Inspector shows its Audio Source and TerraForge's numbers.", sound.gameObject));
                }
                foreach (var w in weatherSounds)
                {
                    var weather = w;
                    string layers = weather.layers.Count == 0 ? "no layers" : string.Join(", ", weather.layers.Select(l => $"{l.layer} {l.volume * 100f:0} %"));
                    inScene.Body.Add(ListRow($"{weather.name}: {(weather.on ? "on" : "off")}, {layers}",
                        "Selects it, so the Inspector shows each layer's loudest volume and the water spots.", weather.gameObject));
                }
                if (TerraForgeWeather.Active == null && weatherSounds.Length > 0)
                    inScene.Body.Add(TfUi.Notice("No TerraForge sky and weather in this scene, so the weather sound plays as a calm, clear day.", TfNotice.Info,
                        TfUi.Button("Go to Sky and weather", "Opens the Sky and weather page.", () => GoTo(Page.SkyAndWeather), TfButtonStyle.Quiet, TfIcon.Arrow)));
                page.Add(inScene);
            }

            // How it works.
            var help = new TfSection("sound", "help", TfKind.More, "How the sound works", () => "Distance and weather");
            help.Body.Add(TfUi.Hint("Placed sound: plays at full loudness within its Near distance, then fades to silence at its Far distance, the same fade as TerraForge (a Custom rolloff on its Audio Source)."));
            help.Body.Add(TfUi.Space(4));
            help.Body.Add(TfUi.Hint("Weather sound: rain, wind, water, birds and insects play everywhere and get louder or quieter with TerraForge Weather, as in the app. "
                + "Water is louder near rivers and lakes. Volumes change by at most 1 a second, so nothing jumps."));
            help.Body.Add(TfUi.Space(4));
            help.Body.Add(TfUi.Hint("Unity plays sound only while the game runs: press Play to hear it. Timeline sound tracks come in with Bring a TerraForge timeline into Unity on the Import and save page."));
            page.Add(help);
            return page;
        }

        /// <summary>One line of text with a Select button.</summary>
        static VisualElement ListRow(string text, string tip, GameObject target)
        {
            var row = TfUi.Row(6);
            row.style.alignItems = Align.Center;
            row.style.marginTop = 4f;
            var label = TfUi.Text(text, TfUi.BodySize, TfUi.Pal.text);
            label.style.flexGrow = 1;
            label.style.flexShrink = 1;
            TfUi.Add(row, label, TfUi.Button("Select", tip, () => Selection.activeGameObject = target, TfButtonStyle.Quiet));
            return row;
        }
    }
}
