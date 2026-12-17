// Plant sway, shared by every TerraForge plant shader. Needs tf_weather's
// weather.wgsl in front (for `weather` and `wind_at`).
// Keep the same as `sway_offset` in sway.rs.

// The furthest a plant's top ever leans, as a share of its height.
const MAX_LEAN: f32 = 0.5;

// How far a point on a plant moves from where the mesh puts it, in metres.
//   root:      world position of the plant's root
//   height:    the point's height above the root, metres (after scaling)
//   bend:      0 at the root, 1 at the top (from the mesh)
//   stiffness: wind speed in m/s at which the top leans half of MAX_LEAN
//   phase:     0..2pi, so neighbours do not move in step
// Wind leans the plant downwind, more at the top than the base, and a
// small flutter rides on top. The flutter only moves while the weather
// clock runs, so plants hold still when Reduce motion is on.
// Rain and snow weigh soft plants down; snow also makes them stiffer.
fn sway_offset(root: vec3<f32>, height: f32, bend: f32, stiffness: f32, phase: f32) -> vec3<f32> {
    let wind = wind_at(root);
    let speed = length(wind);
    let dir = wind / max(speed, 0.0001);
    let wet = weather.precip.z;
    let snow = weather.precip.w;
    let lean = MAX_LEAN * speed / (speed + stiffness) * (1.0 - 0.5 * snow);
    let t = weather.time.x;
    let freq = 0.8 + 6.0 / (stiffness + 2.0);
    let wave = sin(t * freq + phase + dot(root.xz, weather.wind.xy) * 0.35);
    let flutter = wave * (0.25 + 0.5 * weather.wind.w) * lean;
    let across = sin(t * freq * 1.3 + phase * 2.0) * 0.3 * flutter;
    let side = vec2<f32>(-dir.z, dir.x);
    let w = bend * bend * max(height, 0.0);
    let push = (dir.xz * (lean + flutter) + side * across) * w;
    let soft = 4.0 / (stiffness + 4.0);
    let droop = (0.12 * wet + 0.25 * snow) * soft * w;
    // Bending sideways also lowers the top a little, so plants do not stretch.
    let drop = dot(push, push) / max(2.0 * height, 0.01) + droop;
    return vec3<f32>(push.x, -drop, push.y);
}
