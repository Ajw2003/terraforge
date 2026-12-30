
// ---------- Placed objects ----------
// Appended to scene.wgsl, so it shares the Scene and weather uniforms above.

struct ObjectIn {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) color: vec3<f32>,
    // Per-object model matrix, one column per attribute.
    @location(3) m0: vec4<f32>,
    @location(4) m1: vec4<f32>,
    @location(5) m2: vec4<f32>,
    @location(6) m3: vec4<f32>,
    // Preview colour (rgb) and see-through amount (a). On solid objects an a
    // above 0 multiplies their colours by rgb (Set colour while playing).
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
    // Same light, sky, wet, snow and fog as the terrain, from the weather.
    let albedo = apply_wet_and_snow(in.color, n, in.world);
    let l = normalize(weather.light_dir.xyz);
    let light = weather.light_color.rgb * cloud_shadow(in.world);
    let diffuse = max(dot(n, l), 0.0);
    let ambient = mix(weather.sky_horizon.rgb, weather.sky_zenith.rgb, 0.5 + 0.5 * n.y) * 0.45;
    var col = albedo * (light * diffuse + ambient);
    if (look_on()) {
        col = look_light(albedo, n, in.world, 0.0, 0.0);
    }
    return mix(col, weather.fog_color.rgb, fog_amount(scene.camera_pos.xyz, in.world));
}

@fragment
fn fs_object(in: ObjectOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    var o = in;
    if (in.tint.a > 0.0) {
        o.color = in.color * in.tint.rgb;
    }
    return vec4<f32>(shade_object(o, front), 1.0);
}

// Preview ghosts: the object's shape, washed in the preview colour, see-through.
@fragment
fn fs_ghost(in: ObjectOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let lit = shade_object(in, front);
    let col = mix(lit, in.tint.rgb, 0.6);
    return vec4<f32>(col, in.tint.a);
}
