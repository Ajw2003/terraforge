# TerraForge Companion for Unity

Brings a TerraForge scene into Unity (URP) so it looks the same, sky, fog and weather included,
and lets you keep editing it in Unity: weather, objects, plants and ground paint. When you are done,
it saves the changes back into the same TerraForge export folder.

Everything is in one window: **Window > TerraForge**.

## What you need

- Unity 2022.3 with the Universal Render Pipeline (URP 14).
- Player settings: Color Space set to **Linear**.
- No tonemapping, bloom or colour grading on the camera's post-processing, so colours match TerraForge.
- For real tree and rock meshes: the glTFast package, and the export folder somewhere inside `Assets`.
  Without it you get simple stand-in shapes in the right places.

## Try it (about five minutes)

1. In Unity, open **Window > Package Manager**, press **+**, choose **Add package from disk**,
   and pick `unity/com.terraforge.companion/package.json` from this repository.
2. In the Package Manager, select **TerraForge Companion**, open **Samples** and press
   **Import** next to **Test scene**.
3. Open **Window > TerraForge**. On the **Scene** tab, set **Export folder** to
   `Assets/Samples/TerraForge Companion/0.1.0/Test scene`.
4. Press **Check what this export will make**, read the list, then press **Import into this scene**.
5. Check nothing is mirrored. Click the **Y** cone on the Scene view gizmo to look straight down
   (the gizmo's Z arrow then points to the top of the screen). You should see:
   - the tall red post in the **top left** corner;
   - a row of eight rocks starting at the **bottom right** corner and running **left**;
   - four bushes starting at the same corner and running **up**;
   - the hill and the pine trees on the **left** half, grass only on the **right** half,
     and a patch of flowers in the **top right** corner;
   - in the morning light (8:00), the sun shining from the **left**.
   That is how TerraForge's own top view looks, with the same side up. If any of these is the
   other way round, tell me which one.
6. Open the **Sky and weather** tab and press a preset, for example **Foggy**. The sky, fog and
   plants should change at once. Edit > Undo takes it back.
7. On the **Plants** tab, turn on the brush and paint some grass in the Scene view. Hold Shift
   to remove. Each stroke is one undo step.
8. On the **Scene** tab, press **Check what will be saved**, then **Save these changes to TerraForge**.
   Every file that is replaced first gets a copy next to it ending in `.before-unity`.

## The window

- **Scene**: pick an export folder, see what it will make, import it, and save your changes back.
- **Sky and weather**: presets first, then the main sliders. Rarely used settings are folded
  under **More settings**. **Weather moves** turns cloud drift, wind and rain on or off.
- **Objects**: a brush that places the chosen object kind, with a preview ring that says how many
  it will add before you click. **Put selected objects on the ground** fixes objects after you
  reshape the ground.
- **Plants**: a brush that paints how thick each plant kind grows, plus how far away plants are drawn.
- **Ground paint**: a brush that paints the ground layers (grass, dirt, rock and so on).
- **Water**: add **TerraForge Water** to a GameObject and give it TerraForge's `water.json`.
  Turn on **Depth Texture** and **Opaque Texture** in the URP asset first. Game code can make
  ripples and rock skips with `TerraForgeRipples` (docs/WATER.md, "Unity").
- **Settings**: **Reduce motion** stops all weather movement and keeps it still.

Press Esc in the Scene view to put a brush down. Every change can be undone with Edit > Undo.

## Particle effects

TerraForge's Effects tab exports an effect with **File > Export effect for Unity**. Put the
exported folder inside `Assets`, select `<name>.effect.json` and choose
**Assets > TerraForge > Build particle effect**. You get a prefab of ordinary Particle Systems
with a **TerraForge Effect** component (water height, splash on touching water, ripples, hold
still). Details and what does not carry over exactly: `docs/EFFECTS.md` in the TerraForge
repository. Like the rest of this package, it has not been opened in Unity yet.

## Painted and stylised looks

TerraForge's Look panel (Ink on paper, Soft toon, Watercolour and others) comes over too:

1. Add the **TerraForge Look** renderer feature to your URP Renderer once (select the Universal
   Renderer Data asset, press **Add Renderer Feature**, choose **TerraForge Look**). It draws the
   ink outlines, hatching and paper over the picture, and does nothing while no look needs it.
2. Add **TerraForge > TerraForge Look** to the scene. Pick a look from the component's menu (the
   three dots), or choose **Load look.json from TerraForge...** for a file from TerraForge's
   **File > Export look for Unity**. **Show Before** compares with the scene as it is lit.
3. The ground and plants take the light bands by themselves. Give your own characters and props
   the **TerraForge/Look Lit** shader to get them too. Outlines and hatching reach everything.

Works with URP 14 (Unity 2022.3) and URP 17 (Unity 6). Details: `docs/LOOKS.md` in the TerraForge
repository. Like the rest of this package, it has not been opened in Unity yet.

## Left and right

TerraForge and Unity mirror each other. The package uses one rule everywhere: a TerraForge point
(x, y, z) is (-x, y, z) in Unity. It is the same flip Unity's glTF importers use, so meshes,
ground and placed objects all line up. Details are in the shared export notes, section 0.1a.

## Not tested yet

This was written without Unity, so none of it has been opened in the editor yet.
The C# was compile-checked against a small stand-in of Unity's API, which catches typos and wrong
types in this code but not every Unity detail. The shaders have not been compiled at all.
Please treat the first import as a test, and tell me what looks wrong.

Known limits for now:

- The **Sky and weather** tab and the plant shader need the weather runtime
  (`Runtime/Weather`, built in its own branch). Until that is in, the tab says so.
- Objects do not follow the ground on their own when you sculpt in Unity. Use
  **Put selected objects on the ground**.
- Shaders are found by name, so a player build needs them listed under
  Project Settings > Graphics > Always Included Shaders.
- TerraForge reading the saved folder back in is part of TerraForge's own exporter work.
