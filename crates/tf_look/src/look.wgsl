// The scene look as shaders see it. Matches tf_look::LookUniforms.
struct Look {
    // x: 1 when a look is on, y: light steps (0 = smooth), z: step softness, w: colour strength (saturation)
    a: vec4<f32>,
    // rgb: shadow colour, w: how strongly shadow and light colours paint the scene
    shadow: vec4<f32>,
    // rgb: light colour, w: sky turns to paper (0..1)
    light: vec4<f32>,
    // rgb: ink colour, w: hatching amount
    ink: vec4<f32>,
    // x: gap between hatch lines (reference pixels), y: line width (share of the gap), z: angle (degrees), w: brightness with no lines
    hatch: vec4<f32>,
    // rgb: paper colour, w: how much the picture takes the paper colour
    paper: vec4<f32>,
    // x: grain amount, y: grain size (reference pixels), z: outline width (reference pixels), w: outline amount
    grain: vec4<f32>,
    // x: reference pixels per screen pixel (1080 / view height), y: crease lines (0..1)
    frame: vec4<f32>,
};
