// ---------- Scene parts drawn with a node-graph material ----------
// Placed objects (vs/fs_object_material), whole meshes such as characters
// and modelled meshes (vs/fs_material_mesh), and ground layers
// (vs/fs_ground_material) share this file.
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
    // Set colour's tint while playing, when a is above 0.
    @location(8) tint: vec4<f32>,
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
    out.tint = in.tint;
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

// The light on a material: its own when it is painted, the scene look's when
// one is on, and the usual lit result otherwise.
fn tf_material_lit(m: Surface, n: vec3<f32>, v: vec3<f32>, world: vec3<f32>) -> vec3<f32> {
    if (TF_PAINTED) {
        // The material did its own light and shade.
        return m.base_color + m.emissive;
    }
    if (look_on()) {
        return look_light(apply_wet_and_snow(m.base_color, n, world), n, world, 0.0, 0.0) + m.emissive;
    }
    return tf_scene_lit(m, n, v, world);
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
    var m = material_surface(s);
    if (in.tint.a > 0.0) {
        m.base_color = m.base_color * in.tint.rgb;
    }

    if (TF_CUT_OUT && m.opacity < TF_CUTOUT_LEVEL) {
        discard;
    }
    let model = mat3x3<f32>(in.mx, in.my, in.mz);
    var t = model * box.tangent;
    var b = model * box.bitangent;
    t = normalize(t - n_geo * dot(t, n_geo));
    b = normalize(b - n_geo * dot(b, n_geo));
    let n = normalize(t * m.normal.x + b * m.normal.y + n_geo * m.normal.z);

    let lit = tf_material_lit(m, n, s.view_dir, in.world);
    let col = mix(lit, weather.fog_color.rgb, fog_amount(scene.camera_pos.xyz, in.world));
    let alpha = select(1.0, clamp(m.opacity, 0.0, 1.0), TF_SEE_THROUGH);
    return vec4<f32>(col, alpha);
}

// Size of one repeat of a picture on the ground, in metres. The Unity
// export sets each material layer's tile size to the same.
const TF_GROUND_TILE: f32 = 2.0;

// Normal from the material's tangent-space normal, with the tangent
// (+u) and picture-up (-v) directions given in world space.
fn tf_normal_from(m_normal: vec3<f32>, n_geo: vec3<f32>, tangent: vec3<f32>, up: vec3<f32>) -> vec3<f32> {
    var t = tangent - n_geo * dot(tangent, n_geo);
    var b = up - n_geo * dot(up, n_geo);
    t = t * inverseSqrt(max(dot(t, t), 1e-12));
    b = b * inverseSqrt(max(dot(b, b), 1e-12));
    return normalize(t * m_normal.x + b * m_normal.y + n_geo * m_normal.z);
}

// ---------- Whole meshes (characters, modelled meshes) ----------
// Positions and normals are in world space (already posed). A mesh with
// texture positions uses them; a mesh without sets box_normal to the
// point's normal in its own rest shape, and gets the same box projection as
// placed objects, so pictures stay on the skin while it moves.

struct MeshIn {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) color: vec3<f32>,
    @location(3) uv: vec2<f32>,
    @location(4) box_pos: vec3<f32>,
    @location(5) box_normal: vec3<f32>,
};

struct MeshOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) color: vec3<f32>,
    @location(3) uv: vec2<f32>,
    @location(4) box_pos: vec3<f32>,
    @location(5) box_normal: vec3<f32>,
};

@vertex
fn vs_material_mesh(in: MeshIn) -> MeshOut {
    var out: MeshOut;
    out.pos = scene.view_proj * vec4<f32>(in.position, 1.0);
    out.world = in.position;
    out.normal = in.normal;
    out.color = in.color;
    out.uv = in.uv;
    out.box_pos = in.box_pos;
    out.box_normal = in.box_normal;
    return out;
}

@fragment
fn fs_material_mesh(in: MeshOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    var n_geo = normalize(in.normal);
    if (!front) {
        n_geo = -n_geo;
    }
    let use_box = dot(in.box_normal, in.box_normal) > 0.25;
    let box = tf_box_uv(in.box_pos, in.box_normal);
    let uv = select(in.uv, box.uv, use_box);

    // Tangent frame from how the position and the texture position change
    // across the screen, so it follows the mesh however it is posed.
    let dp1 = dpdx(in.world);
    let dp2 = dpdy(in.world);
    let du1 = dpdx(uv);
    let du2 = dpdy(uv);
    let dp2perp = cross(dp2, n_geo);
    let dp1perp = cross(n_geo, dp1);
    let tangent = dp2perp * du1.x + dp1perp * du2.x;
    let along_v = dp2perp * du1.y + dp1perp * du2.y;

    var s: SurfaceIn;
    s.uv = uv;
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
    let n = tf_normal_from(m.normal, n_geo, tangent, -along_v);
    let lit = tf_material_lit(m, n, s.view_dir, in.world);
    let col = mix(lit, weather.fog_color.rgb, fog_amount(scene.camera_pos.xyz, in.world));
    let alpha = select(1.0, clamp(m.opacity, 0.0, 1.0), TF_SEE_THROUGH);
    return vec4<f32>(col, alpha);
}

// ---------- Ground layers ----------
// The ground is drawn as usual first. Each paint layer that uses a material
// is then drawn over it, see-through by its share of the paint at each
// point (`tf_ground_cover`, one value per grid point), so the layers mix as
// they are painted. Texture positions come from the ground's own x and z.

@group(2) @binding(0) var tf_ground_cover: texture_2d<f32>;
@group(2) @binding(1) var tf_ground_cover_sampler: sampler;

struct GroundIn {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) color: vec4<f32>,
    @location(3) uv: vec2<f32>,
};

struct GroundOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) color: vec4<f32>,
    @location(3) grid_uv: vec2<f32>,
};

@vertex
fn vs_ground_material(in: GroundIn) -> GroundOut {
    var out: GroundOut;
    // The same sum as vs_terrain, so the depth matches exactly.
    out.pos = scene.view_proj * vec4<f32>(in.position, 1.0);
    out.world = in.position;
    out.normal = in.normal;
    out.color = in.color;
    out.grid_uv = in.uv;
    return out;
}

// Ground texture position: one repeat per TF_GROUND_TILE metres, running
// toward -x and -z so it matches the Unity terrain layer (Unity = (-x, y, z)).
fn tf_ground_uv(world: vec3<f32>) -> vec2<f32> {
    return -world.xz / TF_GROUND_TILE;
}

@fragment
fn fs_ground_material(in: GroundOut) -> @location(0) vec4<f32> {
    let size = vec2<f32>(textureDimensions(tf_ground_cover));
    let cover_uv = (in.grid_uv * (size - 1.0) + 0.5) / size;
    let cover = textureSample(tf_ground_cover, tf_ground_cover_sampler, cover_uv).r;
    let n_geo = normalize(in.normal);

    var s: SurfaceIn;
    s.uv = tf_ground_uv(in.world);
    s.world_pos = in.world;
    s.world_normal = n_geo;
    s.view_dir = normalize(scene.camera_pos.xyz - in.world);
    s.vertex_color = vec3<f32>(1.0);
    s.time = weather.time.x;
    s.light_dir = normalize(weather.light_dir.xyz);
    s.light_color = weather.light_color.rgb * cloud_shadow(in.world);
    let m = material_surface(s);

    if (TF_CUT_OUT && m.opacity < TF_CUTOUT_LEVEL) {
        discard;
    }
    // +u runs toward -x; picture-up (-v) runs toward +z.
    let n = tf_normal_from(m.normal, n_geo, vec3<f32>(-1.0, 0.0, 0.0), vec3<f32>(0.0, 0.0, 1.0));
    var col = tf_material_lit(m, n, s.view_dir, in.world);

    // The ground's own marks, as fs_terrain draws them, so they stay visible.
    if (scene.misc.x > 0.0) {
        col = mix(col, col * 0.75, grid_line(in.world.xz / scene.misc.x) * 0.5);
    }
    let accent = vec3<f32>(0.16, 0.39, 0.72);
    col = mix(col, accent, clamp(in.color.a, 0.0, 1.0) * 0.45);
    if (scene.brush.w > 0.5) {
        let d = distance(in.world.xz, scene.brush.xy);
        let r = scene.brush.z;
        let ring_w = max(fwidth(d) * 1.5, r * 0.015);
        let ring = 1.0 - smoothstep(0.0, ring_w, abs(d - r));
        let inside = 1.0 - step(r, d);
        let brush_col = vec3<f32>(0.95, 0.80, 0.35);
        col = mix(col, brush_col, inside * 0.12);
        col = mix(col, brush_col, ring);
    }
    if (scene.marker.w > 0.5) {
        let d = distance(in.world.xz, scene.marker.xy);
        let r = scene.marker.z;
        let ring_w = max(fwidth(d) * 1.5, r * 0.015);
        let ring = 1.0 - smoothstep(0.0, ring_w, abs(d - r));
        col = mix(col, vec3<f32>(0.44, 0.66, 0.86), ring);
    }
    col = mix(col, weather.fog_color.rgb, fog_amount(scene.camera_pos.xyz, in.world));
    let opacity = select(1.0, clamp(m.opacity, 0.0, 1.0), TF_SEE_THROUGH);
    return vec4<f32>(col, clamp(cover, 0.0, 1.0) * opacity);
}
