# Painted and stylised looks

One setting turns the whole scene into ink on paper, soft toon, watercolour and more:
ground, plants, placed objects, characters, water and sky. It is built in `crates/tf_look`
(settings, presets and the shader maths), drawn by `crates/tf_render` (light on each
surface, then a pass over the finished picture), and recreated in Unity URP by
`unity/com.terraforge.companion/Runtime/Look`. If a number here changes, change it in all
three in the same pull request. The Unity presets file is written from the Rust presets
(see "Unity" below), so those two cannot drift apart.

![The six looks: Natural, Ink on paper, Soft toon, Watercolour, Flat and golden, Bold cartoon](looks.png)

## In the editor

Pick **Look** in the scene list (under Sky and weather). The panel shows:

- **Looks** first: Natural, Ink on paper, Soft toon, Watercolour, Flat and golden and Bold
  cartoon. Hold the mouse over one to see it in the view before you choose it.
- **Show: Before / After** to compare with the scene as it is lit. Before only changes the
  view; it is not a change to the scene.
- Six sliders: **Light bands**, **Outline width**, **Hatching**, **Paper wash**, **Paper
  grain** and **Colour strength**. Moving any of them while the look is off turns it on.
- **Advanced**: band edges, shadow, light and painted colours, ink colour, outline strength,
  lines on folds, hatch gap, width, angle and where hatching starts, paper colour, grain size
  and sky as paper.

Every change is one step in History ("Look: Ink on paper", "Look: changed outlines") and
can be undone. A drag on a slider is one step. **File > Export look for Unity (look.json)**
writes `exports/look.json`; **File > Load look (look.json)** reads one back.

The look is not saved with anything else yet: keep a look you like as a look.json.

### The presets

| Look | What it is |
|---|---|
| Natural | No style. |
| Ink on paper | Navy ink outlines and pen hatching on cream paper, light in three flat bands. The ink and paper are Rock Skipping's party-menu colours (`PartyUiTuning.Ink` and `Card`). |
| Soft toon | Soft light bands, gentle outlines, warm light and cool shadows. |
| Watercolour | Paler colour on rough paper, faint brown edges, a paper sky. |
| Flat and golden | Rock Skipping's 3D look: smooth light, golden sun, cool blue shadows, rich colour, no lines. |
| Bold cartoon | Thick black outlines, two hard light bands, strong colour. |

Rock Skipping itself has no hatching or paper shaders: its 3D is flat-shaded with a golden
sun, and its ink-on-paper feel comes from its menus. Ink on paper takes those colours to the
whole scene; Flat and golden is the closest match to its 3D.

Soft toon and Flat and golden change little on flat ground in midday sun, where every
surface gets about the same light. They show on hills, plants and models, and at low sun.

## How it is drawn

1. **Light on each surface** (`tf_look::SCENE_WGSL`, `look_light`): the weather's sun and
   sky light, cut into bands (`tfl_toon`), with the shadow and light colours painted in and
   the colour strength applied. Ground, plants, placed objects (also with node materials set
   to Lit) and characters call it when the look is on. Wrap (how far light reaches round):
   0 ground, 0.2 plants, 0.3 objects and characters.
2. **The look pass** (`tf_look::post_shader`), after the water: sky toward paper, pen
   hatching by brightness, paper wash, ink outlines found from depth (a jump in distance, or a
   fold), then paper grain. It reads copies of the finished colour and depth. Lines fade out
   between 300 and 900 m so far hills do not fill with ink.

Sizes are in reference pixels, pixels of a picture 1080 high, so lines keep their weight at
any size, render out included. Brightness for hatching is taken as the eye sees it (square
root of linear light), so mid-greens are not hatched like shadows.

## Painted material nodes

Materials mode has a group **Painted and ink** (shown with advanced nodes): **Light on
surface**, **Toon steps**, **Hatching**, **Paper grain**, **Ink edge** and **Colour ramp**.
They work the same in the preview, on placed objects and in the Unity shader. A material's
**Lighting** can be **Lit** (the usual light) or **Painted**: base colour plus emissive shown
as they are, so your nodes decide light and shade. A typical toon material: Light on surface
→ Toon steps → Colour ramp → Base colour, with Lighting set to Painted.

## Unity

Set-up, files, global names and known differences are in the shared export notes
("Painted and stylised looks in Unity"). In short:

1. Add the **TerraForge Look** renderer feature to the URP Renderer once
   (**TerraForge > Set up URP for TerraForge** does it).
2. Add **TerraForge > TerraForge Look** to the scene, then pick a look from its menu (the
   three dots) or **Load look.json from TerraForge...**.
3. TerraForge's ground and plant shaders take the light bands. For your own characters and
   props, use **TerraForge/Look Lit**. Outlines, hatching and paper reach everything that
   writes depth.

`LookPresets.cs` is written by a test in `tf_look`. After changing a preset, run
`TF_UPDATE_UNITY=1 cargo test -p tf_look`.

**TerraForge/Look Lit** takes its light and sky colour from **TerraForge Weather**: add that to
the scene too, or Look Lit objects are dark. OpenGL ES 2 is not supported.

The renderer feature uses the render graph in Unity 6. In Unity 6.0 to 6.2 it also works with
URP's Compatibility Mode turned on; Unity 6.3 and later only have the render graph, so the
feature leaves out its Compatibility Mode code there.

On every pull request that changes the Unity package, CI compiles the look's C# with Unity's own
compiler for Unity 6.0 and 6.6, and its shaders with FXC against their URP 17 (docs/WATER.md, "What is
checked"). The Unity test project's **TerraForge > Run water and look check** saves one
picture per preset; [UNITY-TESTING.md](UNITY-TESTING.md) has the steps and TerraForge's own
pictures to compare with. Its sample looks are written by a test here; after changing a preset,
`TF_UPDATE_UNITY=1 cargo test -p tf_look` updates them with `LookPresets.cs`.
