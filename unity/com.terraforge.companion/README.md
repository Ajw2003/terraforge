# TerraForge Companion for Unity

Brings a TerraForge scene into Unity (URP) so it looks the same, sky, fog and weather included,
and lets you keep editing it in Unity: weather, objects, plants and ground paint. When you are done,
it saves the changes back into the same TerraForge export folder. TerraForge timelines (moving
cameras, cuts, moving objects, character animation and changing weather) come in as Unity Timelines.

Everything is in one window: **TerraForge > Open TerraForge window** (also under **Window > TerraForge**).
Each page has its own step-by-step guide at the top. All the guides are also in one file,
[Documentation~/Tutorials.md](Documentation~/Tutorials.md); **TerraForge > Tutorials and help** opens the
window on its **Start here** page.

## What you need

- Unity 6 or later with the Universal Render Pipeline (URP 17 or later).
- Player settings: Color Space set to **Linear**.
- No tonemapping, bloom or colour grading on the camera's post-processing, so colours match TerraForge.
- Timeline (com.unity.timeline 1.7) and uGUI with TextMeshPro (com.unity.ugui 2.0). The Package
  Manager adds them with this package.
- For real tree and rock meshes and animated characters: the glTFast package
  (com.unity.cloud.gltfast), and the export folder somewhere inside `Assets`.
  Without it you get simple stand-in shapes in the right places.
- For water: **Depth Texture** and **Opaque Texture** turned on in your URP settings asset.
  **TerraForge > Set up URP for TerraForge** does this, and adds the TerraForge Look renderer
  feature. It can be undone.
- Not supported: OpenGL ES 2.

## Try it (about five minutes)

1. In Unity, open **Window > Package Manager**, press **+**, choose **Add package from disk**,
   and pick `unity/com.terraforge.companion/package.json` from this repository. (The test project
   in `unity/TestProject` already has it.)
2. Open **TerraForge > Open TerraForge window**. On **Start here**, press the button next to any
   red cross.
3. Still on **Start here**, press **Import the sample scene**. It copies the sample into
   `Assets/Samples/TerraForge Companion` and imports it into the open scene. (The same sample is
   under **Samples** for TerraForge Companion in the Package Manager.)
4. To import it by hand instead: on the **Import and save** page, set **Export folder** to the
   sample folder, press **Check what this export will make**, read the list, then press
   **Import into this scene**.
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
6. Open the **Sky and weather** page and press a preset, for example **Foggy**. The sky, fog and
   plants should change at once. Edit > Undo takes it back.
7. On the **Plants** page, turn on the brush and paint some grass in the Scene view. Hold Shift
   to remove. Each stroke is one undo step.
8. On the **Import and save** page, press **Check what will be saved**, then **Save these changes to TerraForge**.
   Every file that is replaced first gets a copy next to it ending in `.before-unity`.

### Try the timeline (about three minutes, after the steps above)

9. On the **Import and save** page, under **Bring a TerraForge timeline into Unity**, set **Timeline folder**
   to `Assets/Samples/TerraForge Companion/0.1.0/Test scene/timeline`.
10. Press **Check what this timeline will make**. It should list 2 cameras with 2 cuts, the bush
    and the character moving, and the Weather track. Then press **Import timeline**.
11. Open **Window > Sequencing > Timeline** and select **TerraForge timeline: Test shot** in the
    Hierarchy. Drag the playhead, or press Play in the Game view. You should see:
    - 0 to 6 s, camera **Wide**: looking across the ground from beyond its far edge (the +Z side),
      sliding toward the hill side while the last bush slides away from the rocks' corner,
      turns half round and grows, and a capsule walks along the dirt path;
    - 6 s, a hard cut to camera **Close**, looking at the tall red post;
    - morning (8:00) turning into evening (19:00), with clouds and fog thickening and rain
      starting near the end.
12. Stop the Timeline. The sky goes back to the scene's own weather; the Timeline never changes
    the weather settings that **Save these changes to TerraForge** writes.

The sample timeline was written by TerraForge's own timeline exporter (`tf_timeline::unity`).
It has no character file, so the character is a stand-in capsule.

## The window

The pages are listed on the left, in four groups. Every page starts with a line saying what to
do, then **Step by step**, the tutorial for that page (fold it away once you know it). Rest the
mouse on any button or setting to read what it does.

- **Start here**: checks the project is ready (URP, Linear colour, water's depth texture, the
  look feature, and the optional glTFast and 2D Sprite packages) with a button to fix each one,
  lists what the open scene already has, and has a button for each job.
- **Import and save**: pick an export folder, see what it will make, import it, and save your
  changes back. Below that, bring in a TerraForge timeline folder (made by **File > Export
  timeline for Unity**).
- **Sky and weather**: presets first, then the main sliders. Rarely used settings are folded
  under **More settings**. **Weather moves** turns cloud drift, wind and rain on or off.
- **Water**: add lakes and rivers from TerraForge's `water.json`, switch each one between
  **Realistic** and **Ink**, and build them again from a newer file. A scene import adds the
  water for you when the export's `scene.json` names a `water.json`. Game code can make ripples
  and rock skips with `TerraForgeRipples` (docs/WATER.md, "Unity").
- **Sound**: bring in TerraForge's `sound.json`: one 3D Audio Source per placed sound, fading
  with distance as in TerraForge, and a **TerraForge Weather Sound** whose rain, wind, water,
  birds and insects follow the weather. A scene import adds it when `scene.json` names a
  `sound.json`, and timeline sound tracks come in as Audio Tracks.
- **Look**: add a TerraForge Look, pick one of the six looks, load a `look.json`, and compare
  with **Show before**.
- **Objects**: a brush that places the chosen object kind, with a preview ring that says how many
  it will add before you click. **Put selected objects on the ground** fixes objects after you
  reshape the ground. **Check materials in an objects export…** reads the `objects.json` from
  TerraForge's **Export objects for Unity**, lists which objects get which node-graph material, and
  **Use these materials** makes them and puts them on (new objects from the brush get them too).
  **Check physics in an objects export…** does the same for TerraForge's physics settings, and
  **Use this physics** gives those objects their colliders and Rigidbodies.
- **Plants**: a brush that paints how thick each plant kind grows, plus how far away plants are drawn.
- **Ground paint**: a brush that paints the ground layers (grass, dirt, rock and so on).
- **Particle effects**: pick an `.effect.json` and build its prefab.
- **Pictures**: lists the TerraForge picture folders in the project and sets them up again.
- **Library models**: models sent from TerraForge's Library (**Prepare models > Send to Unity**)
  become prefabs with a LOD Group, one level per detail level, in `Assets/TerraForge/Library`.
  They are made by themselves when the models arrive; **Make prefabs now** does it by hand.
  Needs glTFast. Tags become asset labels, so `l:pirate` in the Project window finds those models.
- **Settings**: **Reduce motion** stops all weather movement and keeps it still.

Press Esc in the Scene view to put a brush down. Every change can be undone with Edit > Undo.

## What the timeline import makes

One GameObject named **TerraForge timeline: <name>** with a Playable Director, and a Timeline file
in `Assets/TerraForge/Timelines/<name>`. Inside it:

- **Cameras**: one Camera each, moved and turned by its own track. Each camera also has a
  **Shots** track that turns it on only during its shots, so the cuts are hard cuts. The cameras
  draw over your scene camera while their shot plays.
- **Moving objects**: the TerraForge object with that id in the imported scene gets an Animator and
  a track. Its slope tilt stays as placed. Import the scene before the timeline.
- **Characters**: a **Character: <name>** holder that follows its move track, with the character's
  `.glb` inside it playing the animation strips. Overlapping strips cross-fade as in TerraForge.
  If a strip doesn't play, set **Animation** to **Mecanim** in the `.glb`'s import settings and
  import the timeline again.
- **Weather**: a **Timeline weather** object. While the Timeline plays or you scrub it, it shows
  that moment's time of day, clouds, fog, rain, snow and wind, using the Timeline time as the
  weather clock. Untick **Drives weather** on it to see the scene's own weather instead.

Importing the same timeline again replaces the GameObject; the old Timeline file stays in Assets.
Everything can be undone with Edit > Undo.

## Particle effects

TerraForge's Effects tab exports an effect with **File > Export effect for Unity**. Put the
exported folder inside `Assets`, select `<name>.effect.json` and choose
**Assets > TerraForge > Build particle effect**. You get a prefab of ordinary Particle Systems
with a **TerraForge Effect** component (water height, splash on touching water, ripples, hold
still). Details and what does not carry over exactly: `docs/EFFECTS.md` in the TerraForge
repository. It has not been opened in Unity yet.

## Game UI (menus and HUD)

TerraForge's Menus and HUD tab exports with **File > Export game UI for Godot and Unity**. Choose
**TerraForge > Build game UI from screens.json** and pick `screens.json` in the exported
`game_ui` folder. You get a `TerraForge UI` object with a Canvas per screen (Canvas Scaler set to
the same reference size and Match), TextMeshPro text, Buttons, Sliders, Toggles, filled bars and
layout groups. Its **TerraForge Ui Events** component has On Button Pressed (the button's name),
On Message and On Value Set events, and `SetValue("Score", 10)` updates fill-ins like
`Score: {Score}`. Screens that pause the game set `Time.timeScale` to 0 while they are up. If your
project uses the new Input System, replace the EventSystem's Standalone Input Module with the
Input System UI Input Module (its Inspector has a button for it). Details: `docs/GAME-UI.md` in
the TerraForge repository. It has not been opened in Unity yet.

## Pictures from TerraForge

Copy a folder saved by TerraForge's **Render images** tool (the PNGs and
`terraforge-images.json`) into `Assets`. Each picture the list names comes in as a sprite
with see-through edges, no mipmaps, exact colours, the right Max Size, pixels per unit and
pivot. Sprite sheets are cut into one sprite per frame when the **2D Sprite** package is
installed (Window > Package Manager). Without it a sheet comes in as one sprite and the
Notices list says how to fix that. A setting you change by hand stays until TerraForge saves
that picture again. Details are in the shared export notes, "Unity PNG import settings".

## Painted and stylised looks

TerraForge's Look panel (Ink on paper, Soft toon, Watercolour and others) comes over too:

1. Add the **TerraForge Look** renderer feature to your URP Renderer once (**TerraForge > Set up
   URP for TerraForge**, or select the Universal Renderer Data asset, press **Add Renderer
   Feature** and choose **TerraForge Look**). It draws the
   ink outlines, hatching and paper over the picture, and does nothing while no look needs it.
2. Add **TerraForge > TerraForge Look** to the scene. Pick a look from the component's menu (the
   three dots), or choose **Load look.json from TerraForge...** for a file from TerraForge's
   **File > Export look for Unity**. **Show Before** compares with the scene as it is lit.
3. The ground and plants take the light bands by themselves. Give your own characters and props
   the **TerraForge/Look Lit** shader to get them too. Outlines and hatching reach everything.

Works with URP 17 and later (Unity 6 and later). It uses the render graph; URP's
Compatibility Mode works too in Unity 6.0 to 6.2, and Unity 6.3 and later only have the render
graph. Details: `docs/LOOKS.md` in the TerraForge repository.

## Checking the package

CI compiles the package's C# with Unity's own compiler for Unity 6.0 and 6.6, and its shaders
against those versions' URP 17. To see water and looks in Unity, open `unity/TestProject` from
this repository in Unity 6 and choose **TerraForge > Run water and look check**. It writes
`report.txt` and seven pictures (one per look, plus ink water) to `unity/TestProject/CheckResults`.
`docs/UNITY-TESTING.md` in the TerraForge repository has the steps, what to look for and
TerraForge's own pictures of the same scene, in `unity/TestProject/Reference`.

## Left and right

TerraForge and Unity mirror each other. The package uses one rule everywhere: a TerraForge point
(x, y, z) is (-x, y, z) in Unity. It is the same flip Unity's glTF importers use, so meshes,
ground and placed objects all line up. Details are in the shared export notes, section 0.1a.

## What has been tried in Unity

CI compiles the C# with Unity's own compiler and the shaders against URP 17. The water and
look check has been run in Unity 6.3 and passed. The scene import, brushes, timeline, effects,
pictures and Library parts have not been tried in the editor yet, so treat their first use as a
test and say what looks wrong.

Known limits for now:

- Objects do not follow the ground on their own when you sculpt in Unity. Use
  **Put selected objects on the ground**.
- Shaders are found by name, so a player build needs them listed under
  Project Settings > Graphics > Always Included Shaders.
- TerraForge reading the saved folder back in is part of TerraForge's own exporter work.
- Timeline: the Timeline API calls, blend times between overlapping character strips, and
  character `.glb` animation import have not been tried in Unity. Moving objects assume the
  TerraForge scene's root is where the import put it (not moved, turned or scaled).
- Materials: the exported material shaders compile only inside Unity, so a shader error shows in
  the Console and the Notices list says which material didn't load.
- The picture importer (`Editor/ImageImporter.cs`) and the sheet cutter (`Editor/SheetCutter.cs`,
  built only when the 2D Sprite package is installed) compile against a stand-in of Unity's API,
  with and without the 2D Sprite package, but have not been run in Unity.
