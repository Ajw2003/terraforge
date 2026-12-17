// ---------- Placed objects drawn with a node-graph material ----------
// Built per material by `ObjectMaterials`: tf_weather's WGSL, scene.wgsl,
// objects.wgsl, the material's `material_surface` (tf_material), its
// `tf_image_<i>` declarations (group 1), the constants TF_CUT_OUT,
// TF_CUTOUT_LEVEL, TF_SEE_THROUGH and TF_PAINTED, then this file.
//
// Imported objects have no texture coordinates, so the material's uv comes
// from a box projection in the object's own space: each point uses the side
// of a box its surface faces most, and pictures repeat once per metre of the
// object's own size. The Unity export does the same (`_TFBoxUV`), so a
// material looks the same on the object there.

@group(1) @binding(0) var tf_sampler: sampler;

struct MaterialOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) color: vec3<f32>,
    @location(3) local_pos: vec3<f32>,
    @location(4) local_normal: vec3<f32>,
    // The model matrix's first three columns, to turn the box sides into
    // world directions for normal maps. Same for every corner of an object.
    @location(5) mx: vec3<f32>,
    @location(6) my: vec3<f32>,
    @location(7) mz: vec3<f32>,
};

@vertex
fn vs_object_material(in: ObjectIn) -> MaterialOut {
    let model = mat4x4<f32>(in.m0, in.m1, in.m2, in.m3);
    let world = model * vec4<f32>(in.position, 1.0);
    var out: MaterialOut;
    out.pos = scene.view_proj * world;
    out.world = world.xyz;
    out.normal = (model * vec4<f32>(in.normal, 0.0)).xyz;
    out.color = in.color;
    out.local_pos = in.position;
    out.local_normal = in.normal;
    out.mx = in.m0.xyz;
    out.my = in.m1.xyz;
    out.mz = in.m2.xyz;
    return out;
}

struct BoxUv {
    uv: vec2<f32>,
    // Object-space directions of +u and of "up" in the picture (-v).
    tangent: vec3<f32>,
    bitangent: vec3<f32>,
};

// Keep in step with tf_box_uv in tf_material's urp.rs.
fn tf_box_uv(p: vec3<f32>, n: vec3<f32>) -> BoxUv {
    let a = abs(n);
    var b: BoxUv;
    if (a.y >= a.x && a.y >= a.z) {
        let s = select(-1.0, 1.0, n.y >= 0.0);
        b.uv = vec2<f32>(p.x, p.z * s);
        b.tangent = vec3<f32>(1.0, 0.0, 0.0);
        b.bitangent = vec3<f32>(0.0, 0.0, -s);
    } else if (a.x >= a.z) {
        let s = select(-1.0, 1.0, n.x >= 0.0);
        b.uv = vec2<f32>(-p.z * s, -p.y);
        b.tangent = vec3<f32>(0.0, 0.0, -s);
        b.bitangent = vec3<f32>(0.0, 1.0, 0.0);
    } else {
        let s = select(-1.0, 1.0, n.z >= 0.0);
        b.uv = vec2<f32>(p.x * s, -p.y);
        b.tangent = vec3<f32>(s, 0.0, 0.0);
        b.bitangent = vec3<f32>(0.0, 1.0, 0.0);
    }
    return b;
}

// Light from the sky around a surface facing `n`, as the other objects get it.
fn tf_scene_ambient(n: vec3<f32>) -> vec3<f32> {
    let ground = weather.sky_horizon.rgb * 0.5;
    let sky = mix(weather.sky_horizon.rgb, weather.sky_zenith.rgb, max(n.y, 0.0));
    return mix(ground, sky, n.y * 0.5 + 0.5) * 0.45;
}

// The material preview's URP Lit lighting, with the weather's light, sky,
// cloud shadows, wet and snow.
fn tf_scene_lit(m: Surface, n: vec3<f32>, v: vec3<f32>, world: vec3<f32>) -> vec3<f32> {
    let base = apply_wet_and_snow(m.base_color, n, world);
    let metallic = clamp(m.metallic, 0.0, 1.0);
    let perceptual = clamp(m.roughness, 0.0, 1.0);
    let roughness = max(perceptual * perceptual, 0.0078125);
    let r2 = roughness * roughness;
    let one_minus_reflectivity = 0.96 * (1.0 - metallic);
    let reflectivity = 1.0 - one_minus_reflectivity;
    let diffuse = base * one_minus_reflectivity;
    let specular = mix(vec3<f32>(0.04), base, metallic);
    let grazing = clamp((1.0 - perceptual) + reflectivity, 0.0, 1.0);

    let l = normalize(weather.light_dir.xyz);
    let h = normalize(l + v);
    let nh = clamp(dot(n, h), 0.0, 1.0);
    let lh = clamp(dot(l, h), 0.0, 1.0);
    let d = nh * nh * (r2 - 1.0) + 1.00001;
    let spec_term = r2 / ((d * d) * max(0.1, lh * lh) * (roughness * 4.0 + 2.0));
    let light = weather.light_color.rgb * cloud_shadow(world);
    let direct = (diffuse + specular * spec_term) * light * clamp(dot(n, l), 0.0, 1.0);

    let nv = clamp(dot(n, v), 0.0, 1.0);
    let f = (1.0 - nv) * (1.0 - nv) * (1.0 - nv) * (1.0 - nv);
    let ambient = tf_scene_ambient(n);
    let r = reflect(-v, n);
    let reflection = mix(sky_color(r) * 0.45, tf_scene_ambient(r), sqrt(perceptual));
    let surface_reduction = 1.0 / (r2 + 1.0);
    let indirect = ambient * diffuse
        + reflection * surface_reduction * mix(specular, vec3<f32>(grazing), f);
    return direct + indirect + m.emissive;
}

@fragment
fn fs_object_material(in: MaterialOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    var n_geo = normalize(in.normal);
    if (!front) {
        n_geo = -n_geo;
    }
    let box = tf_box_uv(in.local_pos, in.local_normal);

    var s: SurfaceIn;
    s.uv = box.uv;
    s.world_pos = in.world;
    s.world_normal = n_geo;
    s.view_dir = normalize(scene.camera_pos.xyz - in.world);
    s.vertex_color = in.color;
    s.time = weather.time.x;
    s.light_dir = normalize(weather.light_dir.xyz);
    s.light_color = weather.light_color.rgb * cloud_shadow(in.world);
    let m = material_surface(s);

    if (TF_CUT_OUT && m.opacity < TF_CUTOUT_LEVEL) {
        discard;
    }
    let model = mat3x3<f32>(in.mx, in.my, in.mz);
    var t = model * box.tangent;
    var b = model * box.bitangent;
    t = normalize(t - n_geo * dot(t, n_geo));
    b = normalize(b - n_geo * dot(b, n_geo));
    let n = normalize(t * m.normal.x + b * m.normal.y + n_geo * m.normal.z);

    var lit = tf_scene_lit(m, n, s.view_dir, in.world);
    if (TF_PAINTED) {
        // The material did its own light and shade.
        lit = m.base_color + m.emissive;
    } else if (look_on()) {
        lit = look_light(apply_wet_and_snow(m.base_color, n, in.world), n, in.world, 0.0, 0.0) + m.emissive;
    }
    let col = mix(lit, weather.fog_color.rgb, fog_amount(scene.camera_pos.xyz, in.world));
    let alpha = select(1.0, clamp(m.opacity, 0.0, 1.0), TF_SEE_THROUGH);
    return vec4<f32>(col, alpha);
}
