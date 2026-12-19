# Drawing: the renderer, looks, materials, textures, painting and effects

This page covers the crates that decide what things look like and put them on screen: the
renderer, the painted and stylised looks, materials, the texture maker, 3D texture painting, the
node graph they share, and particle effects. What each does for the person using it is in
docs/RENDER-ART.md, docs/LOOKS.md, docs/MATERIALS.md, docs/TEXTURES.md, docs/TEXTURE-PAINTING.md
and docs/EFFECTS.md.

## How drawing works here

TerraForge draws with **wgpu** (https://wgpu.rs), a Rust graphics library that talks to DirectX
12, Vulkan or Metal, whichever the computer has. It's the layer Unity hides from you: where Unity
has a render pipeline and materials, TerraForge has its own small renderer in `tf_render` that
sends meshes and numbers to the graphics card each frame.

Code that runs on the graphics card is a **shader**, written in **WGSL**, wgpu's shader language.
WGSL reads like Rust; HLSL (Unity's shader language) does the same work with C-style words. Many
of TerraForge's shaders exist three times: in WGSL for TerraForge, in HLSL for the Unity companion
package, and in Rust for previews and tests on the CPU, always with the same maths. The toon
(cel-shading) light bands, for example:

```rust
// crates/tf_look/src/stylise.rs: on the CPU, for previews and tests
pub fn toon(x: f32, steps: f32, softness: f32) -> f32 {
    let n = (steps + 0.5).floor().max(1.0);
    let t = x.clamp(0.0, 1.0) * n;
    let w = softness.clamp(0.0001, 1.0);
    (t.floor() + smoothstep(1.0 - w, 1.0, fract(t))) / n
}
```

```wgsl
// crates/tf_look/src/stylise.wgsl: on the graphics card in TerraForge
fn tfl_toon(x: f32, steps: f32, softness: f32) -> f32 {
    let n = max(floor(steps + 0.5), 1.0);
    let t = clamp(x, 0.0, 1.0) * n;
    let w = clamp(softness, 0.0001, 1.0);
    return (floor(t) + smoothstep(1.0 - w, 1.0, fract(t))) / n;
}
```

```hlsl
// unity/com.terraforge.companion/Runtime/Look/Shaders/TerraForgeStylise.hlsl: in Unity
float tfl_toon(float x, float steps, float softness)
{
    float n = max(floor(steps + 0.5), 1.0);
    float t = saturate(x) * n;
    float w = clamp(softness, 0.0001, 1.0);
    return (floor(t) + smoothstep(1.0 - w, 1.0, frac(t))) / n;
}
```

```python
def toon(x, steps, softness):
    n = max(math.floor(steps + 0.5), 1.0)
    t = min(max(x, 0.0), 1.0) * n
    w = min(max(softness, 0.0001), 1.0)
    return (math.floor(t) + smoothstep(1.0 - w, 1.0, t % 1.0)) / n
```

When you change one, change the others, so TerraForge, its previews and Unity keep looking the
same. Shader files are plain text loaded with `include_str!` (the file's text is built into
the program), so editing a `.wgsl` file and rebuilding is enough.

## The renderer: tf_render

Draws the 3D view into a picture in memory (an "offscreen" texture), which the interface then
shows. Drawing into memory rather than straight to the window is what lets the same code render
movie frames and icons without a window.

| File | What's in it |
|---|---|
| `crates/tf_render/src/lib.rs` | `ViewportRenderer` (everything the 3D view draws, every frame), `SceneUniforms` (the numbers every shader gets), `FrameSettings`, `MAX_RAIN_DROPS`, `MAX_SNOWFLAKES` |
| `crates/tf_render/src/offscreen.rs` | `OffscreenImage`, `DrawParts`: drawing a frame without a window |
| `crates/tf_render/src/water.rs` | `WaterRenderer` |
| `crates/tf_render/src/materials.rs`, `crates/tf_render/src/painted.rs` | drawing objects with their materials and painted textures |
| `crates/tf_render/src/frustum.rs` | `Frustum`: skipping what the camera can't see |
| `crates/tf_render/src/shaders/` | the WGSL shaders: `scene.wgsl` (sky, terrain, rain, snow), `objects.wgsl`, `foliage.wgsl`, `water.wgsl`, `object_material.wgsl`, `painted.wgsl` |
| `crates/tf_render/tests/offscreen.rs` | renders real frames (skipped on a computer without a graphics card) |

| To change | Open | Change |
|---|---|---|
| how the sky, ground, rain or snow look | `crates/tf_render/src/shaders/scene.wgsl` | |
| how placed objects and characters are lit | `crates/tf_render/src/shaders/objects.wgsl` | |
| how water looks | `crates/tf_render/src/shaders/water.wgsl` | (and its numbers in `crates/tf_water/src/gpu.rs`) |
| how many raindrops and snowflakes are drawn | `crates/tf_render/src/lib.rs` | `MAX_RAIN_DROPS`, `MAX_SNOWFLAKES` |

To try a shader change quickly, `cargo run -p tf_render --example water_closeup` renders the
water in several weathers into pictures (`crates/tf_render/examples/water_closeup.rs`).

## Painted and stylised looks: tf_look

One look for the whole scene (toon light, pen hatching, paper grain, ink outlines, painted colour
ramps), with ready-made presets, and the same helpers as material nodes.

| File | What's in it |
|---|---|
| `crates/tf_look/src/settings.rs` | `LookSettings`, `LookPreset`, `LookUniforms` |
| `crates/tf_look/src/stylise.rs` | the helpers on the CPU: `toon`, `hatch`, `paper`, `ink_edge`, `ramp3` |
| `crates/tf_look/src/stylise.wgsl` | the same helpers on the graphics card |
| `crates/tf_look/src/scene_light.wgsl`, `crates/tf_look/src/post.wgsl` | lighting the scene, and drawing hatching, paper and outlines over the picture |
| `crates/tf_look/src/lib.rs` | puts the shader text together; `look_json` for Unity |

| To change | Open | Change |
|---|---|---|
| the ready-made looks | `crates/tf_look/src/settings.rs` | `LookPreset` |
| how toon bands, hatching or ink lines are worked out | `crates/tf_look/src/stylise.wgsl` | and `crates/tf_look/src/stylise.rs`, and the Unity HLSL file |

## The node graph: tf_graph

One graph with no screen code, shared by materials, the texture maker and Logic: nodes with ids
and canvas positions, and links from an output pin to an input pin. An input takes one link, an
output can feed many, and links never make a loop. `Graph<K>` is generic: `K` is the kind of node,
as in C#'s `Graph<TNode>`. The canvas that draws it is `apps/terraforge/src/graph_view.rs`.

| File | What's in it |
|---|---|
| `crates/tf_graph/src/lib.rs` | `Graph`, `Node`, `NodeId`, `Link`, `InPin`, `OutPin`, `NodeKind` |
| `crates/tf_graph/src/arrange.rs` | `auto_arrange`: tidying a graph |

## Materials: tf_material

A material is a node graph describing a surface. TerraForge turns it into WGSL for its own preview
and into HLSL for Unity's URP, and works out a small preview picture for every node on the CPU.

| File | What's in it |
|---|---|
| `crates/tf_material/src/nodes.rs` | `Op` (every material node), `MatNode`, pins and their types |
| `crates/tf_material/src/material.rs` | `Material`: the graph, surface mode and lighting; files |
| `crates/tf_material/src/eval.rs` | working out each node's preview on the CPU |
| `crates/tf_material/src/codegen.rs` | `generate`: the graph as shader code (WGSL or HLSL) |
| `crates/tf_material/src/wgsl.rs`, `crates/tf_material/src/urp.rs` | the whole preview shader, and the Unity URP shader around the generated code |
| `crates/tf_material/src/preview.rs` | the live preview on the graphics card |
| `crates/tf_material/src/export.rs` | sending materials to Unity |
| `crates/tf_material/src/bake.rs` | baking a material into pictures |

To add a material node, add its case to `Op` in `crates/tf_material/src/nodes.rs`, then follow the
compiler: every `match` on `Op` (its pins, its preview in `eval.rs`, its shader code in
`codegen.rs`) stops building until it handles the new node.

## The texture maker: tf_texture

Noise, patterns and filters linked in a graph, every step shown as a picture, baked into tiling
maps (colour, normal, roughness, metallic, height, emissive, occlusion). All on the CPU.

| File | What's in it |
|---|---|
| `crates/tf_texture/src/nodes.rs` | `TexOp` (every texture node), `TexNode`, `Catalogue` (the list of nodes to pick from) |
| `crates/tf_texture/src/eval.rs` | `Evaluator`, `bake`: working the graph out into pictures |
| `crates/tf_texture/src/ops.rs` | what each node does to the pictures |
| `crates/tf_texture/src/noise.rs` | the noises: value, cells, blocks, gradients |
| `crates/tf_texture/src/presets.rs` | `Preset`: the ready-made textures |
| `crates/tf_texture/src/texture.rs` | `TextureDoc`, `RESOLUTIONS`, files |
| `crates/tf_texture/src/export.rs` | PNGs for Unity |

| To change | Open | Change |
|---|---|---|
| the ready-made textures | `crates/tf_texture/src/presets.rs` | `Preset` |
| a node's maths | `crates/tf_texture/src/ops.rs` | its case in `compute` |
| the sizes offered | `crates/tf_texture/src/texture.rs` | `RESOLUTIONS` |

## 3D texture painting: tf_paint

Painting straight onto a model: strokes land in the model's UV layout, in a stack of layers, and
the stack is combined into a texture set.

| File | What's in it |
|---|---|
| `crates/tf_paint/src/project.rs` | `Project` (one model's painting), `PaintDoc`, `RESOLUTIONS` |
| `crates/tf_paint/src/layer.rs` | `Layer`, `LayerKind`, `BlendMode`, masks |
| `crates/tf_paint/src/brush.rs` | `Brush`, `Stroke`, `Symmetry`, stencils |
| `crates/tf_paint/src/composite.rs` | `composite`: the layer stack into one texture set |
| `crates/tf_paint/src/bake.rs` | `MeshBake`: where each texture pixel is on the model |
| `crates/tf_paint/src/bvh.rs` | `Bvh`: finding the triangle under the brush quickly |
| `crates/tf_paint/src/presets.rs` | `brushes`, `smart_materials`, `masks`: the ready-made ones |
| `crates/tf_paint/src/export.rs`, `crates/tf_paint/src/save.rs` | PNGs for Unity, and saving |

| To change | Open | Change |
|---|---|---|
| the ready-made brushes | `crates/tf_paint/src/presets.rs` | `brushes` |
| the smart materials | `crates/tf_paint/src/presets.rs` | `smart_materials` |

## Particle effects: tf_fx

Emitters, forces, colour and size over life, trails and sub-emitters, run in fixed steps (like
Play mode) so a preview always plays the same. The editor draws from the simulation's particles;
`unity.rs` turns an effect into Unity Particle Systems for the companion package.

| File | What's in it |
|---|---|
| `crates/tf_fx/src/effect.rs` | `Effect`, `Emitter`, `Spawn`, `Burst`, `Shape`, `Forces` |
| `crates/tf_fx/src/curve.rs` | `Curve`, `Gradient`, `Range`: values over a particle's life |
| `crates/tf_fx/src/sim.rs` | `Sim`, `Particle`, `STEP`, `MAX_PARTICLES`: running an effect |
| `crates/tf_fx/src/presets.rs` | `Preset`: the ready-made effects |
| `crates/tf_fx/src/file.rs` | `.tfx.json` files |
| `crates/tf_fx/src/unity.rs` | `to_unity` |
| `crates/tf_fx/src/art.rs` | built-in particle pictures and shapes |

| To change | Open | Change |
|---|---|---|
| the ready-made effects | `crates/tf_fx/src/presets.rs` | `Preset` |
| the most particles | `crates/tf_fx/src/sim.rs` | `MAX_PARTICLES` (and `MAX_PARTICLES_PER_EMITTER` in `crates/tf_fx/src/effect.rs`) |
| how gravity, wind and drag push particles | `crates/tf_fx/src/sim.rs` | `Sim` |

## Tests

Most of these crates test inside their files: `cargo test -p tf_material` and so on. Tests that
need a graphics card, such as `crates/tf_render/tests/offscreen.rs`, skip themselves on a computer
without one.

Source of truth: `crates/tf_render`, `crates/tf_look`, `crates/tf_graph`, `crates/tf_material`,
`crates/tf_texture`, `crates/tf_paint` and `crates/tf_fx`. Change this page with them.
