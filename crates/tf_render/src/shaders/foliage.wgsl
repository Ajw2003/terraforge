// Grass, plants and trees. Needs weather.wgsl, scene.wgsl and tf_foliage's
// sway.wgsl in front. One instanced draw per plant kind.

struct PlantIn {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) color: vec3<f32>,
    @location(3) bend: f32,
    @location(4) root: vec3<f32>,
    @location(5) yaw: f32,
    @location(6) scale: f32,
    @location(7) stiffness: f32,
    @location(8) phase: f32,
    @location(9) shade: f32,
    @location(10) fade: f32,
};

struct PlantOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) color: vec3<f32>,
    @location(3) bend: f32,
};

fn turn(v: vec3<f32>, yaw: f32) -> vec3<f32> {
    let c = cos(yaw);
    let s = sin(yaw);
    return vec3<f32>(v.x * c - v.z * s, v.y, v.x * s + v.z * c);
}

@vertex
fn vs_plant(in: PlantIn) -> PlantOut {
    var size = in.scale;
    // Small plants shrink away in the distance, so far grass costs nothing.
    if (in.fade > 0.0) {
        let d = distance(scene.camera_pos.xz, in.root.xz);
        size *= 1.0 - smoothstep(in.fade * 0.75, in.fade, d);
    }
    let local = turn(in.position, in.yaw) * size;
    let world = in.root + local + sway_offset(in.root, local.y, in.bend, in.stiffness, in.phase);
    var out: PlantOut;
    out.pos = scene.view_proj * vec4<f32>(world, 1.0);
    out.world = world;
    out.normal = turn(in.normal, in.yaw);
    out.color = in.color * in.shade;
    out.bend = in.bend;
    return out;
}

// Lit plant colour: wet plants are darker and shine, snow settles on
// up-facing parts and tops in patches, thin leaves let light through.
fn plant_color(in: PlantOut, front: bool) -> vec3<f32> {
    var n = normalize(in.normal);
    if (!front) {
        n = -n;
    }
    let wet = weather.precip.z;
    let snow_cover = weather.precip.w;
    var albedo = in.color * (1.0 - 0.35 * wet);
    let top = smoothstep(0.35, 0.85, n.y);
    let blotch = value_noise(in.world.xz * 0.9 + vec2<f32>(in.world.y * 0.7));
    let amount = snow_cover * (top * 1.1 + in.bend * 0.35);
    let snowy = smoothstep(blotch - 0.08, blotch + 0.08, amount);
    albedo = mix(albedo, vec3<f32>(0.90, 0.92, 0.95), snowy);

    let l = normalize(weather.light_dir.xyz);
    let light = weather.light_color.rgb * cloud_shadow(in.world);
    let diffuse = max(dot(n, l), 0.0);
    let through = max(dot(-n, l), 0.0) * 0.35 * (1.0 - snowy);
    let ambient = mix(weather.sky_horizon.rgb, weather.sky_zenith.rgb, 0.5 + 0.5 * n.y) * 0.45;
    var col = albedo * (light * (diffuse + through) + ambient);
    if (look_on()) {
        col = look_light(albedo, n, in.world, 0.2, through);
    }

    let view = normalize(scene.camera_pos.xyz - in.world);
    let shine = pow(max(dot(reflect(-l, n), view), 0.0), 24.0);
    col += light * shine * wet * 0.3 * (1.0 - snowy);

    return mix(col, weather.fog_color.rgb, fog_amount(scene.camera_pos.xyz, in.world));
}

@fragment
fn fs_plant(in: PlantOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    return vec4<f32>(plant_color(in, front), 1.0);
}

// Brush preview: see-through, tinted blue for plants that will be added and
// amber for plants that will be removed (scene.misc.z = 1).
@fragment
fn fs_plant_ghost(in: PlantOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let add_tint = vec3<f32>(0.16, 0.40, 0.71);
    let remove_tint = vec3<f32>(0.75, 0.48, 0.14);
    let tint = select(add_tint, remove_tint, scene.misc.z > 0.5);
    return vec4<f32>(mix(plant_color(in, front), tint, 0.55), 0.55);
}
