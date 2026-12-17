// Scene look for lit surfaces (ground, placed objects, plants, characters).
// Needs tf_weather's WGSL (weather, cloud_shadow), stylise.wgsl and the
// `look` uniform. Light and colour only; hatching, paper and ink lines are
// drawn over the finished picture (post.wgsl).

fn look_on() -> bool {
    return look.a.x > 0.5;
}

// Light and colour of a surface with the scene look. `wrap` softens the
// dark side (0 for ground), `through` adds light shining through thin leaves.
fn look_light(albedo: vec3<f32>, n: vec3<f32>, world: vec3<f32>, wrap: f32, through: f32) -> vec3<f32> {
    let l = normalize(weather.light_dir.xyz);
    let shadow = cloud_shadow(world);
    var amount = tfl_light_amount(n, l, wrap);
    if (look.a.y >= 1.0) {
        amount = tfl_toon(amount, look.a.y, look.a.z);
    }
    let light = weather.light_color.rgb * shadow;
    let ambient = mix(weather.sky_horizon.rgb, weather.sky_zenith.rgb, 0.5 + 0.5 * n.y) * 0.45;
    var col = albedo * (light * (amount + through) + ambient);
    let lit = amount * shadow;
    col = col * mix(vec3<f32>(1.0), look.shadow.rgb, look.shadow.w * (1.0 - lit));
    col = col * mix(vec3<f32>(1.0), look.light.rgb, look.shadow.w * lit);
    let grey = dot(col, vec3<f32>(0.2126, 0.7152, 0.0722));
    return max(mix(vec3<f32>(grey), col, look.a.w), vec3<f32>(0.0));
}
