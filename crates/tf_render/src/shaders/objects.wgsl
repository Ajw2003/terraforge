
// ---------- Placed objects ----------
// Appended to scene.wgsl, so it shares the Scene uniforms above.

struct ObjectIn {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) color: vec3<f32>,
    // Per-object model matrix, one column per attribute.
    @location(3) m0: vec4<f32>,
    @location(4) m1: vec4<f32>,
    @location(5) m2: vec4<f32>,
    @location(6) m3: vec4<f32>,
    // Preview colour (rgb) and see-through amount (a). Unused for solid objects.
    @location(7) tint: vec4<f32>,
};

struct ObjectOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) color: vec3<f32>,
    @location(3) tint: vec4<f32>,
};

@vertex
fn vs_object(in: ObjectIn) -> ObjectOut {
    let model = mat4x4<f32>(in.m0, in.m1, in.m2, in.m3);
    let world = model * vec4<f32>(in.position, 1.0);
    var out: ObjectOut;
    out.pos = scene.view_proj * world;
    out.world = world.xyz;
    // Sizes are the same on every axis, so the model matrix turns normals correctly.
    out.normal = (model * vec4<f32>(in.normal, 0.0)).xyz;
    out.color = in.color;
    out.tint = in.tint;
    return out;
}

fn shade_object(in: ObjectOut, front: bool) -> vec3<f32> {
    var n = normalize(in.normal);
    // Thin parts like leaves are seen from both sides.
    if (!front) {
        n = -n;
    }
    let l = normalize(scene.sun_dir.xyz);
    let diffuse = max(dot(n, l), 0.0);
    let ambient = mix(scene.fog.rgb, scene.sky_top.rgb, 0.5 + 0.5 * n.y) * 0.45;
    var col = in.color * (scene.sun_color.rgb * diffuse + ambient);
    let dist = distance(in.world, scene.camera_pos.xyz);
    let fog_amount = 1.0 - exp(-dist * scene.fog.a);
    return mix(col, scene.fog.rgb, clamp(fog_amount, 0.0, 1.0));
}

@fragment
fn fs_object(in: ObjectOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    return vec4<f32>(shade_object(in, front), 1.0);
}

// Preview ghosts: the object's shape, washed in the preview colour, see-through.
@fragment
fn fs_ghost(in: ObjectOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let lit = shade_object(in, front);
    let col = mix(lit, in.tint.rgb, 0.6);
    return vec4<f32>(col, in.tint.a);
}
