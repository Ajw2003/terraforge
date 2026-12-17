// Drawn over the finished scene when a look is on: sky turned to paper,
// pen hatching by brightness, paper colour and grain, and ink outlines found
// from the depth picture. Needs stylise.wgsl and look.wgsl in front.

struct PostScene {
    view_proj: mat4x4<f32>,
    inv_view_proj: mat4x4<f32>,
    camera_pos: vec4<f32>,
    brush: vec4<f32>,
    misc: vec4<f32>,
    marker: vec4<f32>,
};

@group(0) @binding(0) var<uniform> scene: PostScene;
@group(0) @binding(1) var<uniform> look: Look;
@group(0) @binding(2) var scene_color: texture_2d<f32>;
@group(0) @binding(3) var scene_depth: texture_depth_2d;

const SKY_DISTANCE: f32 = 100000.0;

@vertex
fn vs_post(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let uv = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4<f32>(uv * 2.0 - 1.0, 0.0, 1.0);
}

// Distance from the camera to what pixel `px` shows, in metres.
fn look_distance(px: vec2<i32>) -> f32 {
    let size = vec2<i32>(textureDimensions(scene_depth));
    let p = clamp(px, vec2<i32>(0), size - vec2<i32>(1));
    let d = textureLoad(scene_depth, p, 0);
    if (d >= 1.0) {
        return SKY_DISTANCE;
    }
    let uv = (vec2<f32>(p) + 0.5) / vec2<f32>(size);
    let ndc = vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, d, 1.0);
    let w = scene.inv_view_proj * ndc;
    return distance(w.xyz / w.w, scene.camera_pos.xyz);
}

// 0..1: how strongly an ink outline is drawn at `px`.
fn look_outline(px: vec2<i32>, d0: f32) -> f32 {
    if (look.grain.z <= 0.0 || look.grain.w <= 0.0) {
        return 0.0;
    }
    let r = i32(max(round(look.grain.z / max(look.frame.x, 0.0001)), 1.0));
    let dl = look_distance(px + vec2<i32>(-r, 0));
    let dr = look_distance(px + vec2<i32>(r, 0));
    let du = look_distance(px + vec2<i32>(0, -r));
    let dd = look_distance(px + vec2<i32>(0, r));
    // Outside edges: a neighbour much nearer or farther than this pixel.
    let near = min(min(dl, dr), min(min(du, dd), d0));
    let far = max(max(dl, dr), max(max(du, dd), d0));
    let jump = (far - near) / max(near, 0.001);
    let outside = smoothstep(0.06, 0.14, jump);
    // Folds and creases: the surface bends (second difference of 1/distance).
    let i0 = 1.0 / d0;
    let bend = (abs(1.0 / dl + 1.0 / dr - 2.0 * i0) + abs(1.0 / du + 1.0 / dd - 2.0 * i0)) / i0;
    let crease = smoothstep(0.015, 0.04, bend) * look.frame.y;
    // Lines fade out far away so distant hills do not fill with ink.
    let fade = 1.0 - smoothstep(300.0, 900.0, near);
    return max(outside, crease) * fade * look.grain.w;
}

@fragment
fn fs_post(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    let px = vec2<i32>(frag.xy);
    var col = textureLoad(scene_color, px, 0).rgb;
    let scale = look.frame.x;
    let d0 = look_distance(px);
    let sky = d0 >= SKY_DISTANCE * 0.5;
    let luma = vec3<f32>(0.2126, 0.7152, 0.0722);

    // Sky turned toward plain paper.
    if (sky) {
        let lum = dot(col, luma);
        col = mix(col, look.paper.rgb * mix(0.86, 1.0, clamp(lum * 2.0, 0.0, 1.0)), look.light.w);
    }

    // Brightness as the eye sees it (the picture is linear light).
    let seen = sqrt(max(dot(col, luma), 0.0));

    // Pen hatching where the picture is dark.
    let tone = clamp(seen / max(look.hatch.w, 0.001), 0.0, 1.0);
    let p = frag.xy * scale / max(look.hatch.x, 1.0);
    var ink = tfl_hatch(tone, p, look.hatch.y, look.hatch.z) * look.ink.w;
    ink = select(ink, 0.0, sky);

    // Colour gives way to paper, keeping light and dark, then ink.
    let washed = look.paper.rgb * clamp(seen * 1.3, 0.0, 1.0);
    col = mix(col, washed, select(look.paper.w, 0.0, sky));
    ink = max(ink, look_outline(px, d0));
    col = mix(col, look.ink.rgb, clamp(ink, 0.0, 1.0));

    // Paper grain over everything.
    let g = frag.xy * scale / max(look.grain.y, 0.5);
    col = col * tfl_paper(g, look.grain.x);
    return vec4<f32>(max(col, vec3<f32>(0.0)), 1.0);
}
