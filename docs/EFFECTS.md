# Effects

The **Effects** tab makes particle effects: sparks, smoke, splashes, spell trails, portals and
ink splatters. Think of Unreal's Niagara made simple: an effect is a few **emitters**, each
throwing out particles with its own shape, forces, colours and look. You see it move on a small
stage with water, and you export it to Unity as ordinary Particle Systems.

![Effects mode](effects.png)

## Using it

| Where | What is there |
|---|---|
| Tool options strip | While a preset is showing: **Apply** (use it), **Add to my effect** (put its emitters beside yours), **Cancel**. |
| Viewport | The stage: water (or ground), a grid, the effect, and ripples where particles reach the water. The corner says how many particles there are. |
| Inspector | **Start from a preset** first, then **Preview** (Play the effect, Start again, a time slider, water and wind on the stage), **Effect** (name, plays once or repeats, length, how the preview moves), **Emitters** and the selected emitter's settings, **Files**. |

Controls on the stage: drag to turn around the effect, middle mouse to slide, wheel to come closer,
**Space** to play or pause, **F** to frame the particles again. Esc cancels a preset preview and
Enter applies it.

Every change is one undo step in the editor's shared history (Ctrl+Z, Ctrl+Y), named in words
("Used Portal swirl", "Changed Sparks"). One slider drag is one step.

**Reduce motion** (Settings) keeps the stage still: it shows one moment of the effect until you
press Play the effect, and a played effect stops at its end instead of starting over.

### Presets

| Preset | What it is |
|---|---|
| Sparks | Hot sparks that fly up, fall and bounce once on the ground. |
| Smoke | Soft grey smoke that rises slowly and drifts with the wind. |
| Splash | Water drops thrown up that fall back and ripple where they land. |
| Ripple ring | Rings that spread out flat on the water and fade. |
| Magic trail | A glowing ribbon with twinkles, for a spell flying through the air. |
| Portal swirl | A standing ring of light that swirls and pulls sparkles into its middle. |
| Ink splatter | Ink drops that fly out and leave flat blots where they land, for an ink-on-paper look. |
| Skipping stone | A stone's ink trail, with a splash and a ripple each time it skips. |

### An emitter's settings

**Simple** detail shows the common settings; **Full** detail (Settings) shows the rest.

- **Starts**: all the time, each time the effect touches water, or from another emitter
  (a sub-emitter, started when a particle of that emitter is born, ends or hits water).
- **Spawning**: a steady rate per second, per metre travelled, and bursts (how many, when,
  repeated how often).
- **Shape**: point, ball, half ball, cone, box, ring or line, with its size.
- **Start**: life, speed, size, colour (a random mix of two), rotation and spin, each a range.
- **Over life**: a colour gradient (Fade out, Fade in and out, No change, or your own colour
  stops) and a size curve (Steady, Grow, Shrink, Grow then shrink, Pop then shrink slowly).
- **Forces**: gravity, wind (from Sky and Weather when **Wind from Sky and Weather** is on),
  drag, wander, swirl around the up axis, and a pull towards a point that can make particles
  vanish when they arrive.
- **Trail**: a ribbon behind each particle, with its length, width and colour.
- **Water**: notice the water, bounce, vanish when hitting it, and ask for a ripple there.
- **Look**: a built-in picture (soft dot, spark streak, puff, ring, twinkle star, ink blots, smoke
  puffs), your own .png with a flip-book grid, or a 3D shape (cube, pebble, crystal shard, petal
  or leaf); normal or **Glow**;
  facing the camera, lying flat or stretched along the motion; and a **Material** from Materials
  mode, used in Unity.

The preview is drawn with simple flat shapes in the editor. Materials from Materials mode show
in Unity only.

## Files

- **Save effect...** / **Open effect...** (File menu or the Inspector): one `<name>.tfx.json`
  file (format `terraforge.effect`, version 1) with every emitter. Opening an effect that has
  settings out of range fixes them and says what changed in the Notices list. Your own pictures
  are stored by path.
- **Export effect for Unity**: writes `exports/unity_effects/<name>/` with `<name>.effect.json`,
  the built-in pictures and shapes it uses (PNG and OBJ), copies of your own pictures, and
  `unity-import.txt` with the steps.

## In Unity

1. Put the exported folder anywhere inside the Unity project's `Assets` folder.
2. Install the TerraForge Companion package (`unity/com.terraforge.companion`).
3. Select `<name>.effect.json` and choose **Assets > TerraForge > Build particle effect**.
   A prefab with the same name appears next to it, and its materials go in a folder beside it.
   Building again replaces both.

The prefab has one Particle System per emitter (sub-emitters sit under the emitter that starts
them) and a **TerraForge Effect** component on its root:

- **Water height**: the world height of the water. Emitters that notice water hit a plane there.
- **Carrier**: when this object dips below Water height, the "each time it touches water"
  emitters start at that point. Call `TouchedWater(point)` yourself for touches it cannot see.
- **Hold still**: shows one still moment, for a Reduce motion setting in your game.
- Ripples: each particle that reaches the water raises `TerraForgeEffect.RippleRequested`
  (position, radius, strength), and the TerraForge water's `TerraForgeRipples.AddImpact` gets it
  too when the water package is in the project.

Axes are converted with the one rule used everywhere: Unity = (-x, y, z). Turns change sign.

### Why Particle Systems and not VFX Graph

Particle Systems work in URP on every platform with no extra package, and each TerraForge setting
has a matching module. VFX Graph needs compute shaders (not on some phones or WebGL), its graphs
cannot be built reliably from a script, and sub-emitters, water hits and ripple messages would
need GPU events. Rebuild an effect in VFX Graph by hand if it needs hundreds of thousands of
particles.

### What does not carry over exactly

The export lists these in its notes (also printed in Unity's Console when you build):

- **Wander** uses Unity's Noise module: similar, not the same pattern.
- **Pull** uses a Particle System Force Field. It cannot make particles vanish at the centre.
  When an emitter also has wind, the two share one strength setting in Unity.
- **Wind** needs a Wind Zone in the scene (the TerraForge Weather component can make one).
- **3D shapes** tumble on all three axes in Unity, a little differently from the preview.
- **Materials** are found by name: set up the material from Materials mode in Unity first,
  with the same name, then build. Without it the emitter uses the plain particle look.

## Not tested yet

The Unity side was written without Unity. Its C# compiles against a small stand-in of Unity's
API, written from memory, which catches typos and type mistakes but not every Unity detail. Two
things to check first: the random start frame of a flip book (Unity may count it in frames or
as a share of the sheet), and how strongly the drag and swirl compare with the preview.
Nothing was tried on Windows.
