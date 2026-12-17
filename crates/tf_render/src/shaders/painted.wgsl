// ---------- Models with painted texture sets (texture painting) ----------
// Built by `PaintedModels`: the object material shader with a plain
// `material_surface`, then this file. Group 1 holds the sampler (binding 0,
// from object_material.wgsl) and the four painted maps. Positions,
// normals and tangents are in world space.
//
// TerraForge puts UV (0, 0) at the bottom left; the maps' first row is the
// top, so v is flipped when reading. Normal maps are green-up, like Unity.

@group(1) @binding(1) var tf_paint_base: texture_2d<f32>;
@group(1) @binding(2) var tf_paint_orm: texture_2d<f32>;
@group(1) @binding(3) var tf_paint_normal: texture_2d<f32>;
@group(1) @binding(4) var tf_paint_glow: texture_2d<f32>;

struct PaintedIn {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) tangent: vec4<f32>,
};

struct PaintedOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) tangent: vec4<f32>,
};

@vertex
fn vs_painted(in: PaintedIn) -> PaintedOut {
    var out: PaintedOut;
    out.pos = scene.view_proj * vec4<f32>(in.position, 1.0);
    out.world = in.position;
    out.normal = in.normal;
    out.uv = in.uv;
    out.tangent = in.tangent;
    return out;
}

@fragment
fn fs_painted(in: PaintedOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let uv = vec2<f32>(in.uv.x, 1.0 - in.uv.y);
    let base = textureSample(tf_paint_base, tf_sampler, uv).rgb;
    let orm = textureSample(tf_paint_orm, tf_sampler, uv).rgb;
    let nt = textureSample(tf_paint_normal, tf_sampler, uv).rgb * 2.0 - 1.0;
    let glow = textureSample(tf_paint_glow, tf_sampler, uv).rgb;

    var n_geo = normalize(in.normal);
    var sign = 1.0;
    if (!front) {
        n_geo = -n_geo;
        sign = -1.0;
    }
    var t = in.tangent.xyz - n_geo * dot(in.tangent.xyz, n_geo);
    if (dot(t, t) < 1e-8) {
        t = cross(n_geo, vec3<f32>(0.0, 1.0, 0.0001));
    }
    t = normalize(t);
    let b = cross(n_geo, t) * in.tangent.w * sign;
    let n = normalize(t * nt.x + b * nt.y + n_geo * max(nt.z, 0.0));

    var m: Surface;
    m.base_color = base;
    m.metallic = orm.b;
    m.roughness = orm.g;
    m.normal = vec3<f32>(0.0, 0.0, 1.0);
    m.emissive = vec3<f32>(0.0);
    m.opacity = 1.0;
    let v = normalize(scene.camera_pos.xyz - in.world);
    // Baked occlusion darkens the light that comes from all around.
    let lit = tf_material_lit(m, n, v, in.world) * mix(1.0, orm.r, 0.7) + glow;
    let col = mix(lit, weather.fog_color.rgb, fog_amount(scene.camera_pos.xyz, in.world));
    return vec4<f32>(col, 1.0);
}
