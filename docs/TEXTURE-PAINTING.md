# Texture painting

Paint straight onto a model in Model mode, in layers, and take the result to
Unity as a URP Lit texture set or inside the model's `.glb`.

## Using it

1. In Model mode pick a model and choose **Paint texture** in the Tool shelf
   (key `7`).
2. If the model has no UV layout, the Inspector offers **Unwrap UVs now**.
3. Pick a picture size (2048 suits a prop seen up close) and press
   **Start painting**. The model gets a grey base and an empty paint layer.
   While the editor works out the model's edges, gaps and shade, a spinner
   shows in the Inspector.
4. Paint with the left mouse button. `[` and `]` change the size. Each stroke
   is one step in History (for example "Painted on Paint 1 (Crate)").

### Brush

- Presets: Soft round, Hard round, Ink pen, Dry brush, Raise, Carve, Glow.
- Size (metres), hardness, flow; spacing in Advanced.
- **Paints into**: base colour, roughness, metallic, height, glow. Height 0.5
  is flat; higher raises, lower carves. Height becomes the normal map.
- **Mirror** left-right, top-bottom or front-back, across the model's middle.
- **Stencil**: a picture laid over the view; the brush only paints where it is
  light. Place it with the sliders, or Ctrl+drag in the view.
- **Clone**: Alt+click where to copy from, then paint.
- **Project a picture**: place a picture over the model and press Project. It
  lands on the faces you can see; hidden faces are left alone.

### Layers

- Paint layers and fill layers. A fill covers the whole model with plain
  values, a texture from the texture maker or a material from the material
  editor, repeated and tinted as you like.
- Opacity, nine blend modes, and which channels each layer changes.
- **Duplicate** copies the picked layer above it. To take a layer to another
  model, press Ctrl+C (or right-click the layer and pick **Copy**), pick the
  other painted model and press Ctrl+V. Painted layers are stretched to the
  other model's texture size. Each paste is one undo step.
- Masks: show all, hide all, or smart masks worked out from the model's shape
  (worn edges, dirt in gaps, shadowed places, facing up, from the bottom up)
  with amount, softness and breakup. Tick **Paint on the mask** to show or
  hide parts by hand.
- Smart materials add ready-made layer stacks: Ink on paper, Worn paint on
  metal, Rusty iron, Dusty stone, Mossy rock, Old wood.

### Saving

- **Save texture set for Unity** writes PNGs to
  `exports/textures/<model>/` with a note on which URP Lit slot each goes in:
  `_BaseColor` (sRGB), `_MetallicSmoothness` (Metallic in R, Smoothness in A),
  `_Normal` (green up, as Unity expects), `_Occlusion`, `_Height` (16-bit) and
  `_Emission` when something glows, plus `_ORM` for other engines.
- Exporting the model as `.glb` carries the painted maps inside it (base
  colour, occlusion-roughness-metallic, normal, emission). `.fbx` does not; use
  the texture set with it.
- Paintings are saved with the scene (**File > Save scene** and autosave), so
  opening the scene brings them back.
- **Save painting** also keeps one model's layers in `paintings/<model>/`;
  **Open saved painting** reads them back, to carry a painting to another
  scene or model.

## How it is built

- `crates/tf_paint`: layers, masks, brushes, strokes with tile-level undo,
  mesh bakes (UV coverage, position, normal, occlusion, edges), layer mixing,
  Unity PNG sets and saving. No GPU or UI code; tested on its own.
- `crates/tf_render/src/painted.rs`: a pipeline for painted models with their
  own four maps; changed corners of a map are sent alone while painting.
- `apps/terraforge/src/texture_paint/`: the tool, Inspector and the glue that
  bakes in the background, mixes changed texels and sends them to the GPU.
- Undo: `Snapshot.painting` holds either the whole paint document (layer and
  setting changes; planes are shared, so this is cheap) or the tiles one stroke
  changed.
