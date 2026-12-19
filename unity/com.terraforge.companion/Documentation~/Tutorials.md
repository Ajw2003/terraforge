# TerraForge Companion tutorials

Every job the TerraForge Companion does, one step at a time. The same steps show at the top of
each page of the TerraForge window (**TerraForge > Open TerraForge window**), under
**Step by step**. Each tutorial here has the same name as its page.

Everything the window does can be undone with **Edit > Undo** (Ctrl+Z, or Cmd+Z on a Mac).

## Start here

The **Start here** page checks that this Unity project is ready for TerraForge, shows what is
already in the open scene, and has a button for each job.

### Get the project ready

1. Open the window with **TerraForge > Open TerraForge window**. The pages are listed on the left.
2. On **Start here**, look at **Is this project ready?**. A green tick means that part is fine.
   A red cross means it needs fixing. A grey circle is optional.
3. Press the button next to each red cross:
   **Set up URP** or **Fix** sets up the Universal Render Pipeline for TerraForge, with the
   Depth Texture and Opaque Texture that water needs, and the TerraForge Look feature that
   painted looks need. **Use Linear** sets the colour space to Linear, so colours match TerraForge.
4. Press **Install** next to glTFast if you want real trees, rocks and characters instead of
   simple stand-in shapes. Press **Install** next to 2D Sprite if you will bring in sprite sheets.
   Unity reloads once each package is in.
5. When every red cross is gone, the project is ready.

### Pick a job

1. **What is in this Unity scene** lists the TerraForge parts the open scene has. Press **Add**
   or **Open** to go to that part's page.
2. Under **What do you want to do?**, press the job you want. Each page has its own steps at
   the top, like these.
3. Fold away **Step by step** once you know a page. It stays folded on every page, and the
   arrow opens it again. **Open the full guide** opens this whole file.

### Try it with the sample scene

If you have no TerraForge export yet, practise on the small sample scene that comes with the
package: a hill, rocks, bushes, grass, flowers, a tall red post and morning weather.

1. On **Start here**, press **Import the sample scene** (under **Try it with the sample scene**).
   It is also on the **Import and save** page, and in the menu as
   **TerraForge > Import the sample scene**.
2. The sample is copied into `Assets/Samples/TerraForge Companion` and put in the open scene,
   and the Scene view moves to it.
3. Now try the other pages on it: **Sky and weather**, **Objects**, **Plants** and **Ground paint**.
4. Edit > Undo takes the import back.

## Bring a TerraForge scene into Unity

This makes the TerraForge ground, objects, plants and weather in the open Unity scene. You can
then change them in Unity and save the changes back into the same TerraForge folder.

### Import a scene

To practise without an export of your own, press **Import the sample scene** at the top of the
page instead of the steps below.

1. Copy the TerraForge export folder (the one that holds `scene.json`) into your project's
   `Assets` folder. Real meshes from glTFast only work for folders inside `Assets`.
2. Open the scene you want it in, or make a new one with **File > New Scene**.
3. Open the **Import and save** page.
4. Drag the export folder from the Project window onto **Export folder**. For a folder outside
   the project, press **Choose a folder** instead.
5. Press **Check what this export will make** and read the list. Nothing changes yet.
6. Press **Import into this scene**. If the scene already has a TerraForge scene, the button
   says **Replace with this export** instead.
7. Look around in the Scene view. The ground, objects, plants, sky and any water are there.
8. Save the Unity scene with **File > Save**.

### Save your Unity changes back to TerraForge

1. Make your changes: brush objects, plants or ground paint, change the weather, or reshape the
   ground on the **Ground shape** page.
2. On **Import and save**, press **Check what will be saved** and read the list.
3. Press **Save these changes to TerraForge**. Every file that is replaced first gets a copy
   next to it ending in `.before-unity`, so nothing is lost.

### Bring in a timeline

1. In TerraForge, use **File > Export timeline for Unity**.
2. Import the scene first (above), because the timeline moves objects in it.
3. On **Import and save**, under **Bring a TerraForge timeline into Unity**, drag the timeline
   folder onto **Timeline folder**.
4. Press **Check what this timeline will make**, then **Import the timeline**.
5. Open **Window > Sequencing > Timeline**, select **TerraForge timeline:** and its name in the
   Hierarchy, and drag the playhead or press Play.

## Change the sky and weather

The sky, sun, clouds, fog, rain, snow and wind work as they do in TerraForge. A TerraForge
scene import adds them for you.

1. Open the **Sky and weather** page.
2. If the scene has no sky yet, press **Add sky and weather to this scene**.
3. Press a preset under **Presets**, for example **Foggy**. The sky, fog and plants change at
   once. The time of day and the wind direction stay as they are.
4. Drag the sliders under **Settings** to change one thing: **Time of day**, **Clouds**, **Fog**,
   **Rain**, **Snowfall** or **Wind strength**.
5. Open **More settings** for fog height, wind direction, gusts, sunrise and sunset, and wet or
   snowy ground.
6. Untick **Weather moves** to hold clouds, rain and wind still while you work.

## Shape the ground

The **Ground shape** page has TerraForge's sculpt brushes, working on the TerraForge scene's
Unity terrain. **Save back** on the **Import and save** page takes the new shape to TerraForge.

### Sculpt with a brush

1. Open the **Ground shape** page (under **Terrain**).
2. Press a brush: **Raise**, **Lower**, **Smooth**, **Flatten**, **Ramp** or **Erode**.
   The line under the brushes says what it does. The brush turns on by itself.
3. Set **Size** (how wide the circle is, in metres) and **Strength** (how fast the ground
   changes). **Edge** sets how the brush fades: **Soft**, **Linear** or **Hard**.
4. In the Scene view, hold the left mouse button and drag over the ground. With **Raise** or
   **Lower**, hold **Shift** to do the opposite. **Flatten** levels to the height where you
   first clicked.
5. For **Ramp**, click where the slope starts, then where it ends. **Size** sets how wide it
   is. **Esc** cancels the first click.
6. Press **Shape the ground: on** again, or **Esc**, to stop. Each stroke is one step that
   Edit > Undo takes back.

### Erode, start again or bring in a heightmap

1. **Erosion settings** set how the **Erode** brush and **Erode whole ground** wear the ground
   down: more **Rain** cuts deeper channels, a wider **Channel width** looks softer.
2. Under **Whole ground**, **New flat ground** and **New hilly ground** replace the shape,
   and **Erode whole ground** runs rain over all of it. The ground keeps its size, so paint
   layers and plants still line up.
3. If the brush reaches the top or bottom of the terrain, press **Make room**.
4. Press **Put objects on the ground** to move trees and rocks back onto the new shape.
5. Under **Heightmap files**, set **Height of white** and press **Import heightmap** for a
   16-bit RAW or PNG file. **Save heightmap** writes the ground as a 16-bit RAW file.
6. **Select the ground** opens Unity's own terrain tools (Stamp, Set Height, Paint Holes) in
   the Inspector.

## Add lakes and rivers

Water comes from TerraForge's **File > Export water for Unity (water.json)**. A TerraForge scene
import adds the water by itself when the export has `water.json`.

### Get URP ready for water

1. Open the **Water** page.
2. If it says the water can't see the ground under it, press **Set up URP for water**. This
   turns on Depth Texture and Opaque Texture, which the water needs for its shallow edges.

### Add water

1. Copy `water.json` from TerraForge's `exports` folder into your project's `Assets` folder.
   In the TerraForge test project, `Assets/TerraForgeSamples/water.json` is one to try.
2. Drag it from the Project window onto **water.json** on the Water page.
3. Press **Add this water to the scene**. You get a **TerraForge Water** object with one child
   for each lake and river.
4. Look at it in the Scene view. Wind from the weather makes waves, and rain makes rings.

### Change a lake or river

1. Each lake and river is listed under its water object.
2. Pick **Realistic** or **Ink** next to it to change its style. Ink suits the painted looks.
3. Press **Edit** next to it to see all its settings in the Inspector: colours, waves and foam.
4. Press **Build again** to read `water.json` again after TerraForge exports a new one. Changes
   you made in Unity to that water are replaced.

### Ripples in your game

Game code can make ripples and skip stones with `TerraForgeRipples`:

```
TerraForgeRipples.AddImpact(hitPoint, 0.6f);
TerraForgeRipples.Skip(firstTouch, throwDirection, 12f, 8);
```

## Give the scene a painted look

TerraForge's Look panel (Ink on paper, Soft toon, Watercolour and others) works in Unity too.

### Get URP ready for looks

1. Open the **Look** page.
2. If it says the renderer has no TerraForge Look feature, press
   **Add the TerraForge Look feature**. It draws the outlines, hatching and paper.

### Pick a look

1. Press **Add a look to this scene**. It starts as Ink on paper.
2. Press one of the look buttons, for example **Soft toon** or **Watercolour**. Rest the mouse on
   a button to read what that look does.
3. To use a look you made in TerraForge, use **File > Export look for Unity (look.json)** there,
   then press **Load look.json from TerraForge…** and pick the file.
   In the TerraForge test project, `Assets/TerraForgeSamples/Looks` has one file for each look.
4. Tick **Show before** to see the scene without the look, and untick it to compare.
5. Press **Select the look to change single settings** to change light bands, outlines,
   hatching or paper in the Inspector.

### Your own characters and props

1. Outlines, hatching and paper reach everything in the scene.
2. For the light bands and colours too, select your material, and at the top of the Inspector
   set its shader to **TerraForge/Look Lit**.
3. Look Lit takes its light from TerraForge's sky and weather, so add those on the
   **Sky and weather** page.

## Add shapes and models

The **Shapes and models** page adds TerraForge's starting shapes, brings in model files and
moves things about with Unity's own handles.

### Add a shape

1. Open **Shapes and models**.
2. Under **Add a shape**, press a shape. It appears where the Scene view is looking, on the
   ground, and is selected.
3. While it is selected, **Selected shape** shows its settings: size, detail and
   **Smooth shading**.
4. Under **Modifiers**, tick **Mirror X**, **Y** or **Z**, set **Repeat in a row** for copies,
   or **Smooth by subdividing** to round it off. Settings stay, so you can change them later.
5. To keep it as a plain mesh, press **Save as a mesh asset**. The mesh goes to
   `Assets/TerraForge/Models`.

### Bring in a model

1. Open **Bring in a model** and press **Bring in a model…**.
2. Pick a `.glb`, `.gltf`, `.fbx` or `.obj` file. A file outside the project is copied in
   with its textures.
3. glTF files need glTFast. If the page shows a cross, press **Add glTFast** first.

### Move, turn and resize

1. Select something, then press **Move (W)**, **Turn (E)** or **Resize (R)**.
2. Pick **World** or **Local** under **Handles follow**.
3. Tick **Snap moves to the grid** and set the steps. Hold Ctrl (Cmd on a Mac) while turning
   or resizing to use the turn and resize steps.
4. **Put selected on the ground** sets things back on the ground after you move them.

### Find things and edit their shape

1. **In the scene** lists shapes, models and TerraForge objects. Type to search, click to
   select, and use **Hide** or **Lock** to keep things out of the way.
2. **Edit shape** uses Unity's ProBuilder for faces, edges and points. Press
   **Add ProBuilder** if it isn't in the project. Select a model, then press
   **Edit faces, edges and points**.
3. In Unity 6, ProBuilder edits in the Scene view instead of a window: pick **Vertex**,
   **Edge** or **Face** in the **Tool Settings** overlay, or press G to switch. Right-click
   for extrude, inset, bevel and the rest. Esc goes back to moving whole objects.
4. **New ProBuilder shape** draws a new box, cylinder, stairs and more. **Lay out UVs**
   opens ProBuilder's UV editor.

## Paint textures on a model

The **Paint on models** page paints straight onto a model in the Scene view, like the app's
**Paint texture** tool: base colour, roughness, metal, height (bumps) and glow, in layers. It
saves a texture set for Unity's Lit material.

### Start painting

1. Select a model in the Scene view or the Hierarchy, then open **Paint on models**.
2. If the page says the model has no UV layout, press **Lay out the faces**. A TerraForge shape
   needs **Save as a mesh asset** first.
3. Pick a **Picture size** (1024 suits most props) and press **Start painting**. The model gets
   a grey base, an empty paint layer and a painted material.

### Paint

1. Under **Brush**, pick **Paint** and a ready-made brush, such as **Soft round** or **Ink pen**.
2. Tick what the brush paints into, then set the colour and the values.
3. Drag on the model in the Scene view. **Shift** + drag takes paint away, **[** and **]**
   change the size, and **Esc** puts the brush down.
4. Leave **Only paint what faces me** on, so paint doesn't go through to the back. Tick
   **Mirror left and right** to paint both sides at once.
5. **Ctrl+Z** takes a stroke back and **Ctrl+Y** puts it back.

### Layers, masks and smart materials

1. Under **Layers**, press **Add paint layer** to paint on a new layer, or **Add fill layer**
   to cover the whole model with the brush values.
2. Press a **Smart material**, such as **Rusty iron**, to add a ready-made stack that follows
   the model's shape.
3. Pick a layer to change its **Opacity**, **Blend** and, for a fill, its colour, texture and
   **Repeat**.
4. Press **Add a mask** and choose what it **Starts from**: worn edges, dirt in gaps, shade,
   facing up or from the bottom. **Amount**, **Softness** and **Breakup** shape it.
5. Tick **Paint on the mask** to paint where the layer shows. Shift + drag hides it.

### Project a picture

1. Under **Brush**, pick **Project a picture** and choose a **Picture**.
2. Move it with **Across**, **Up and down**, **Size** and **Turn**. It shows faded over the
   Scene view.
3. Press **Project**. It lands on the parts of the model that face you.

### Save

1. Press **Save**. The textures go to `Assets/TerraForge/Paintings/<model>`, as
   `_BaseColor`, `_MetallicSmoothness`, `_Normal` and, when something glows, `_Emission`, and
   the painted material uses them.
2. The layers are kept in a `Layers~` folder beside them. Select the model later and press
   **Open saved painting** to carry on.

## Make and use materials

The **Materials** page makes materials from TerraForge's presets, changes them in the app's
words and puts them on objects.

### Make a material

1. Open **Materials**.
2. Under **Make a material**, type a name and pick the **Lighting**: **Lit** for most
   things, or **Painted** to follow the scene's painted look.
3. Press a preset: **Stone**, **Wood**, **Grass**, **Sand**, **Painted paper**, **Bricks** or
   **Blank**. The material and its picture go to `Assets/TerraForge/Materials`, and the
   material opens for changing.

### Change a material

1. Select an object or a material, or click one under **TerraForge materials in this
   project**. Its settings appear under **Material**, with a ball that shows how it looks.
   Drag the ball to turn it.
2. Change the **Base colour**, **Colour picture** and **Picture repeats**.
3. Pick a **Surface**: **Solid**, **See-through** for glass and water, or **Cut out** for
   leaves and fences. See-through shows **Opacity** and Cut out shows **Cut-out level**.
4. Set **Roughness**, **Metal**, a **Bumps picture** and **Glow**. Tick **Draw both sides** for
   leaves and thin walls. Every change can be undone.
5. A material built into Unity can't be changed. Press **Copy into the project** first.

### Use it on objects

1. Select objects in the Scene view or the Hierarchy.
2. Press **Use on the selection**. With **Also every object of the same kind** ticked, a
   TerraForge object's whole kind gets it, and so do new ones the Objects brush places.
3. For node materials, use Unity's Shader Graph: **Assets > Create > Shader Graph > URP >
   Lit Shader Graph**.

## Give a character a skeleton

The **Characters** page gives a model a skeleton, poses it and makes clips for it, as
TerraForge's Characters mode does.

### Make a skeleton

1. Select a model, or one part of it, that has no skeleton. A shape from **Shapes and
   models** works too.
2. Open **Characters**, and under **What kind of body is it?** pick **Two legs**,
   **Four legs**, **Bendy chain** or **One piece**. A person works best standing up, facing
   forward (+Z), with the arms out to the sides.
3. Press **Guess the joints**. Dots appear on the joints in the Scene view: blue on the
   character's left, orange on its right.
4. Drag any dot that is off. With **Move both sides together** ticked, the other side follows.
5. Set **Bend softness**, then press **Make the skeleton**. The bones and the skinned mesh
   are made, and the skinned mesh is saved in `Assets/TerraForge/Characters`.

A model that already has bones, like a Mixamo or FBX character, needs no skeleton: press
**Use as a character** instead.

### Pose it

1. Press a ready-made pose, like **Arms down** or **Walking step**.
2. Tick **Drag hands and feet**, then drag the handles in the Scene view. The arm or leg bends
   to follow.
3. To turn one bone, pick it under **Pick a bone** and drag Unity's turn handles.
4. **Back to rest** undoes the whole pose. **Left to right** copies one side onto the other.

### Humanoid, clips and controls

1. Under **Humanoid**, press **Make it Humanoid** for a two-legged character, so it can share
   clips with other Humanoid characters, like Mixamo's.
2. Under **Clips**, press **Make the starter clips**, pick one and press **Preview** to see it
   play in the Scene view. **Play it in Play mode** plays it when you press Play.
3. Under **Hand and foot controls for Play mode**, press **Add Animation Rigging** if needed,
   then **Add hand and foot controls**. In Play mode or Timeline, move a target and the hand or
   foot reaches for it.

## Spread objects with a brush

The Objects brush places TerraForge objects (trees, rocks, bushes) on the ground. Import a
TerraForge scene first.

1. Open the **Objects** page.
2. Pick the object to place under **Object**.
3. Turn on **Spread objects**. The Scene view shows a ring with how many objects it will add.
4. Set **Brush size**, **Objects per 100 m²** and **Smallest gap**.
5. Click or drag on the ground in the Scene view to place objects.
6. Hold Shift and drag to remove objects.
7. Open **More settings** to set random turning, leaning with the slope, the
   **Steepest ground** objects go on, how far they **Sink into the ground**, and whether
   **Shift removes every kind**.
8. Press Esc to put the brush down.
9. After you reshape the ground, open **After you change the ground** and press
   **Put selected objects on the ground** or **Put every object on the ground**.

### Materials from TerraForge

1. In TerraForge, use **Export objects for Unity**.
2. Press **Check materials in an objects export…** and pick its `objects.json`.
3. Read the list, then press **Use these materials**. New objects from the brush get them too.

### Physics from TerraForge

1. In TerraForge, set **Physics** on your objects in the Inspector, then use **Export objects for Unity**.
2. Press **Check physics in an objects export…** and pick its `objects.json`.
3. Read the list, then press **Use this physics**. Each object gets its collider, and things that
   move get a Rigidbody. This replaces the colliders they had. Ctrl+Z puts them back.
4. Objects you spread later with the brush need the button again.

## Paint grass and plants

The Plants brush paints how thick each plant grows. Import a TerraForge scene first.

1. Open the **Plants** page.
2. Pick the plant under **Plant**.
3. Turn on **Paint plants**.
4. Set **Brush size**, **Strength**, **Thickness** and
   **Leave bare ground steeper than**, so cliffs stay bare.
5. Drag on the ground in the Scene view to add plants. Each stroke is one undo step.
6. Hold Shift and drag to thin plants out.
7. Press Esc to put the brush down.
8. Open **This plant's settings** to change how many grow in a slot, how scattered they are,
   their sizes, how stiff they are in the wind and how far away they fade.
   **Remove every** clears one plant from all of the ground.
9. Open **Drawing in Unity** to set **Draw distance**, which saves work on big scenes.

## Paint the ground

The Ground paint brush paints the ground's layers, such as grass, dirt and rock. Import a
TerraForge scene first. If the ground has no layers yet, press **Make paint layers**.

### Paint with a brush

1. Open the **Ground paint** page.
2. Pick what the brush does: **Paint**, **Remove**, **Blend** (softens hard edges),
   **Patches** (natural-looking patches) or **Speckles** (small spots).
3. Pick the layer to paint under **Layer**.
4. Turn on **Paint the ground**.
5. Set **Brush size** and **Strength**. Patches and Speckles each add one more setting.
6. Drag on the ground in the Scene view. Hold Shift and drag to do the opposite.
7. Press Esc to put the brush down.

### Paint only where it belongs

1. Open **Only paint where**.
2. Tick **Limit by slope** and set **Slope from** and **Slope to**, for example 35° to 90°
   for rock on cliffs.
3. Tick **Limit by height** and set **Height from** and **Height to**, for example for snow
   on the tops.
4. Paint as usual. The brush skips ground outside the limits, with a soft edge.

### Change the layers

1. Open **Layers**. Top to bottom is TerraForge's order.
2. Click a colour to change it, or type a new name and press Enter.
3. Use **Up** and **Down** to reorder, **Copy** to split a layer in two, and **Remove…** to
   remove one; you pick the layer that takes over its ground.
4. Press **Add a layer** for an empty one (up to 16).
5. Open **Whole ground** to **Auto paint by slope** (grass, dirt, rock and sand from the first
   four layers) or **Fill** the ground with one layer.

To change the ground's shape, use the **Ground shape** page.

## Animate with the timeline

The **Animate** page makes Unity Timelines the way TerraForge's Animate mode makes its
timeline. Everything it adds is an ordinary Timeline track and Animation Clip, so Unity's
Timeline and Animation windows can change it too.

### Make a timeline

1. Open **Animate**, type a name, pick a length, and press **Make a new timeline**. The
   timeline is saved in `Assets/TerraForge/Timelines`, and an object that plays it is added
   to the scene.
2. A TerraForge timeline you saved as `timeline.json` comes in on the **Import and save**
   page instead (press **Bring in a TerraForge timeline**).

### Move something with keys

1. Pick how things move through new keys: **Smooth start and stop**, **Steady**, **Smooth
   start**, **Smooth stop** or **Hold, then jump**.
2. Move the playhead to where the move starts (**Start**, the step buttons or **Scrub**).
3. Select the object, put it where it should be, and press **Key it here**.
4. Move the playhead on, move the object, and key again. Between keys it travels on its own.
5. The keys show as buttons. Press one to go there. **Delete the keys here** takes away the
   keys at the playhead.

A character that plays clips gets an outer "mover" object, and the keys move that, so its
clips keep playing while it travels.

### Characters

1. Pose a character on the **Characters** page, come back, and press **Key the pose**.
   Repeat at other moments to animate it by hand.
2. Or, under **Character clips**, pick a clip like a walk, move the playhead and press **Add
   the clip here**. A clip that starts before the last one ends fades into it.

### Cameras and cuts

1. Line up the Scene view the way the shot should look, then press **Add a camera from the
   Scene view**. It is keyed there and shows from the playhead on.
2. To switch cameras, move the playhead and press **Cut to it here** beside a camera. That
   camera shows until the next cut.
3. Select a camera and key it at other moments to move it, or change its zoom, during a shot.

### Sky and weather

1. Set the weather on the **Sky and weather** page, come back, and press **Key the sky and
   weather here**.
2. Move the playhead, change the weather, and key again. The weather blends between keys.

### Make a video

Press **Add Unity Recorder** once, then **Open the Recorder window**. Add a Movie recorder,
set Recording Mode to Time Interval from 0 to the timeline's length, and press **Start
Recording**.

## Make a particle effect

The **Particle effects** page makes and changes effects like sparks, smoke and splashes, as
TerraForge's Effects tab does. Each effect is a prefab of Unity Particle Systems.

### Start from a ready-made effect

1. Select the object the effect belongs on, like a campfire or a stone, or leave nothing
   selected to put it where the Scene view looks.
2. Open **Particle effects** and press one of the ready-made effects, like **Sparks** or
   **Smoke**. It is copied into `Assets/TerraForge/Effects`, built as a prefab and put in the
   scene.

### Change it

1. Select the effect in the scene. Its settings show at the top of the page.
2. Press **Play** to watch it in the Scene view while you change it.
3. An effect is made of parts, like the sparks and the smoke of a fire. Pick one under
   **Part**, or turn it off, copy it or remove it.
4. Change **How many**, **Life, speed and size**, **Colour**, **Forces** (gravity, wind, air
   drag, wobble, swirl), **Where they come from**, and **Trails and bouncing**. Every change
   can be undone.
5. Press **Save changes to its prefab** so every copy changes, or **Save as a new effect**.
6. **Open in Unity's particle editor** shows every Particle System setting in the Inspector.

### Bring in an effect from TerraForge

1. In TerraForge, use **File > Export effect for Unity**, then copy the whole exported folder
   into your project's `Assets` folder.
2. Under **Bring in an effect from TerraForge**, pick the file ending in `.effect.json` and
   press **Build the effect**. The prefab is made next to the file. Building again replaces it.
3. Find it under **Effects in this project** and press **Put in the scene**.

You can also right-click the `.effect.json` file in the Project window and choose
**TerraForge > Build particle effect**.

## Bring in sound

Sound comes from TerraForge's **File > Export sound for Unity (sound.json)**. A TerraForge scene
import brings the sound in by itself when the export's `scene.json` names a `sound.json`.

1. In TerraForge, use **File > Export sound for Unity**. It writes `sound.json` and a `sounds`
   folder with the sound files.
2. Open the **Sound** page and pick that folder (drag it from the Project window, or press
   **Choose a folder** for one outside the project).
3. Press **Check what this will make** and read the list.
4. Press **Import the sound**. You get a **TerraForge Sounds** object with one child for each
   placed sound and a **Weather sound** child. Sound files from outside the project are copied
   into `Assets/TerraForge/Sounds`.
5. Press **Play** to hear it. Unity plays sound only while the game runs.

### How it sounds

- A placed sound is at full loudness within its **Near** distance and fades to silence at its
  **Far** distance, as in TerraForge.
- The weather sound's rain, wind, water, birds and insects follow **TerraForge Weather**: rain
  gets louder in a storm, birds sing by day and insects at night. Water is louder near rivers
  and lakes. Without TerraForge Weather in the scene it sounds like a calm, clear day.
- Importing the same `sound.json` again replaces the sounds it made before.

Sound tracks on a TerraForge timeline come in with the timeline (**Import and save** page,
**Bring a TerraForge timeline into Unity**), as Unity Audio Tracks.

## Bring in pictures and sprite sheets

Pictures from TerraForge's **Render images** tool (icons, card art, sprite sheets) set
themselves up as sprites.

1. In TerraForge, save pictures with the **Render images** tool.
2. Copy the saved folder, with its PNGs and `terraforge-images.json`, into your project's
   `Assets` folder.
3. Each picture comes in as a sprite with clean edges, exact colours and the right size.
4. For sprite sheets to be cut into frames, install **2D Sprite** on the **Start here** page.
5. Open the **Pictures** page to see every TerraForge picture folder. Press **Set up again** to
   put TerraForge's settings back on a folder's pictures.

A setting you change by hand stays until TerraForge saves that picture again.

## Bring in Library models

Models from TerraForge's Library become prefabs with detail levels (a LOD Group).

1. Install glTFast on the **Start here** page first.
2. In TerraForge's Library, pick a model and open **Prepare for games**.
3. Pick this Unity project's folder, press **Check what will be written**, then **Send to Unity**.
4. Back in Unity, open the **Library models** page. With **Make prefabs by themselves** ticked,
   the prefabs are already made in `Assets/TerraForge/Library`.
5. Press **Make prefabs now** if that box is unticked, and **Check again** after TerraForge sends
   more models.
6. TerraForge's tags become asset labels, so typing `l:pirate` in the Project window finds the
   models tagged pirate.

## Settings

1. Open the **Settings** page (under **Help** at the bottom of the page list).
2. Pick a **Theme**: **Follow Unity** (calm dark with Unity's Dark skin, calm light with its
   Light skin), **Calm dark**, **Calm light** or **High contrast**. These are the same themes
   as TerraForge's own Settings.
3. Tick **Reduce motion** to hold clouds, rain, snow and plant sway still in the Scene view.
4. Untick **Show step by step** to fold these steps away on every page.
5. Tick **Focus mode** to hide the page list and the steps, so only the page shows.
   **F11** turns it on and off.

Settings are kept for every Unity project on this computer.

### Look up a word or a key

1. Press **Glossary** at the top of the window, or **F1** while the window has focus.
   Type part of a word to find it. Words marked **Unity** matter in Unity only.
2. Press **Shortcuts** at the top, or **Ctrl + /** (**Cmd + /** on a Mac), to see every key
   the window and the Scene view use.

### Check that water and looks look right

1. In the TerraForge test project (`unity/TestProject`), choose
   **TerraForge > Run water and look check**.
2. It writes `report.txt` and seven pictures to `unity/TestProject/CheckResults`.
3. Compare them with TerraForge's own pictures in `unity/TestProject/Reference`.
   `docs/UNITY-TESTING.md` in the TerraForge repository says what to look for.
