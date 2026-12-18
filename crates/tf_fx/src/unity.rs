//! Unity export: one Unity Particle System per emitter, described in a JSON
//! file the TerraForge companion package reads (Runtime/Effects).
//!
//! Everything in the file is already in Unity's terms: Unity axes
//! (Unity = (-x, y, z), export notes 0.1a), radians where Unity's scripting
//! API wants radians, Unity module and enum names. The companion only has
//! to copy numbers into modules, so the mapping is tested here in Rust.
//!
//! Why not VFX Graph: see `VFX_GRAPH_NOTE` and the export notes.

use crate::art::{Image, write_png};
use crate::curve::{Curve, Gradient};
use crate::effect::*;
use crate::file::file_stem;
use glam::{Quat, Vec3};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const FORMAT: &str = "terraforge.unity_effect";
pub const VERSION: u32 = 1;

/// Said in every export, because people will ask.
pub const VFX_GRAPH_NOTE: &str = "Exported as Unity Particle Systems, not VFX Graph. Particle Systems work in URP on every platform with no extra package, and each TerraForge setting has a matching module. VFX Graph needs compute shaders (not on some phones and WebGL), its graphs cannot be built reliably from a script, and sub-emitters, water hits and ripple messages would need GPU events. Rebuild an effect in VFX Graph by hand if it needs hundreds of thousands of particles.";

/// The whole effect for Unity.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UnityEffect {
    pub format: String,
    pub version: u32,
    pub name: String,
    /// The effect root's local rotation (x, y, z, w), Unity axes.
    pub rotation: [f32; 4],
    pub systems: Vec<UnitySystem>,
    /// Picture files next to this file, by name.
    pub textures: Vec<String>,
    /// Shape (.obj) files next to this file, by name.
    pub meshes: Vec<String>,
    /// What does not carry over exactly, in plain words.
    pub notes: Vec<String>,
}

/// One Unity Particle System. Field names match the C# class in
/// Runtime/Effects/EffectFile.cs.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UnitySystem {
    pub name: String,
    pub enabled: bool,
    /// "Always", "TouchWater" or "FromOtherEmitter".
    pub start_on: String,
    /// Index of the system this one sits under (for sub-emitters), or -1.
    pub parent: i32,

    // Main module.
    pub duration: f32,
    pub looping: bool,
    pub start_lifetime: [f32; 2],
    pub start_speed: [f32; 2],
    pub start_size: [f32; 2],
    /// Radians.
    pub start_rotation: [f32; 2],
    pub rotation_3d: bool,
    pub start_color_a: [f32; 4],
    pub start_color_b: [f32; 4],
    pub gravity_modifier: f32,
    pub world_space: bool,
    pub max_particles: i32,

    // Emission.
    pub rate_over_time: f32,
    pub rate_over_distance: f32,
    pub bursts: Vec<UnityBurst>,

    // Shape.
    /// "Sphere", "Hemisphere", "Cone", "Box", "Circle" or "SingleSidedEdge".
    pub shape_type: String,
    pub radius: f32,
    /// 0 = only the surface or edge, 1 = the whole volume.
    pub radius_thickness: f32,
    /// Degrees.
    pub angle: f32,
    pub box_size: [f32; 3],
    /// Degrees, Unity Euler angles.
    pub shape_rotation: [f32; 3],

    // Forces.
    pub drag: f32,
    /// Wind Zone multiplier (External Forces module).
    pub wind_multiplier: f32,
    pub noise_strength: f32,
    pub noise_frequency: f32,
    /// Radians per second around the system's Y axis.
    pub orbital_y: f32,
    pub has_force_field: bool,
    pub force_field_position: [f32; 3],
    pub force_field_gravity: f32,
    pub force_field_range: f32,

    // Over life.
    pub color_keys: Vec<UnityColorKey>,
    pub size_keys: Vec<UnityCurveKey>,
    /// Radians per second.
    pub spin_min_keys: Vec<UnityCurveKey>,
    pub spin_max_keys: Vec<UnityCurveKey>,

    // Texture sheet.
    pub sheet_enabled: bool,
    pub tiles_x: i32,
    pub tiles_y: i32,
    pub sheet_cycles: f32,
    pub random_start_frame: bool,

    // Renderer.
    /// "Billboard", "HorizontalBillboard", "Stretch" or "Mesh".
    pub render_mode: String,
    pub length_scale: f32,
    pub velocity_scale: f32,
    pub texture: String,
    pub mesh: String,
    /// "Alpha" or "Additive".
    pub blend: String,
    /// A material from the TerraForge material editor, by name. Empty = plain.
    pub material: String,

    // Trails.
    pub trails_enabled: bool,
    /// Trail lifetime as a share of the particle's lifetime (Unity's way).
    pub trail_ratio: f32,
    pub trail_min_vertex_distance: f32,
    pub trail_width: f32,
    pub trail_keys: Vec<UnityColorKey>,

    // Collision with a plane at the water height.
    pub collision_enabled: bool,
    pub collision_bounce: f32,
    /// 1 = particles end when they hit.
    pub collision_lifetime_loss: f32,
    /// Ripples asked of the water: 0 = none.
    pub ripple_strength: f32,
    pub ripple_radius: f32,

    pub sub_emitters: Vec<UnitySub>,
    /// Share of a parent particle's speed kept (Inherit Velocity module).
    pub inherit_velocity: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UnityBurst {
    pub time: f32,
    pub min_count: i32,
    pub max_count: i32,
    /// 0 = forever.
    pub cycle_count: i32,
    pub repeat_interval: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UnityCurveKey {
    pub time: f32,
    pub value: f32,
    pub in_tangent: f32,
    pub out_tangent: f32,
}

/// One gradient key: Unity gets a colour key and an alpha key at this time.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UnityColorKey {
    pub time: f32,
    pub color: [f32; 4],
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UnitySub {
    /// "Birth", "Death" or "Collision".
    #[serde(rename = "type")]
    pub kind: String,
    /// Index into `systems`.
    pub system: i32,
    pub probability: f32,
}

/// A TerraForge point or direction in Unity axes.
pub fn to_unity(v: Vec3) -> [f32; 3] {
    [-v.x, v.y, v.z]
}

/// A TerraForge rotation in Unity axes (x, y, z, w).
pub fn rotation_to_unity(q: Quat) -> [f32; 4] {
    [q.x, -q.y, -q.z, q.w]
}

fn curve_keys(c: &Curve, scale: f32) -> Vec<UnityCurveKey> {
    c.keys
        .iter()
        .zip(c.tangents())
        .map(|(&(time, value), (i, o))| UnityCurveKey {
            time,
            value: value * scale,
            in_tangent: i * scale,
            out_tangent: o * scale,
        })
        .collect()
}

fn colour_keys(g: &Gradient) -> Vec<UnityColorKey> {
    g.keys
        .iter()
        .map(|&(time, color)| UnityColorKey { time, color })
        .collect()
}

/// The texture file name a sprite sheet uses in the export.
fn texture_name(p: &Picture) -> String {
    match p {
        Picture::Builtin(s) => format!("{}.png", s.file_stem()),
        Picture::File(path) => Path::new(path)
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default(),
    }
}

/// Describe `effect` for Unity.
pub fn describe(effect: &Effect) -> UnityEffect {
    let mut notes = vec![VFX_GRAPH_NOTE.to_string()];
    let mut textures = Vec::new();
    let mut meshes = Vec::new();

    // Each emitter started by another sits under its first parent.
    let mut parent = vec![-1i32; effect.emitters.len()];
    let mut keep = vec![0.0f32; effect.emitters.len()];
    for (i, e) in effect.emitters.iter().enumerate() {
        for s in &e.sub_emitters {
            if s.emitter >= parent.len() {
                continue;
            }
            if parent[s.emitter] < 0 {
                parent[s.emitter] = i as i32;
                keep[s.emitter] = s.keep_speed;
            } else if parent[s.emitter] != i as i32 {
                notes.push(format!(
                    "{}: Unity lets one emitter start another only from one parent, so it starts from {} only.",
                    effect.emitters[s.emitter].name,
                    effect.emitters[parent[s.emitter] as usize].name
                ));
            }
        }
    }

    let systems = effect
        .emitters
        .iter()
        .enumerate()
        .map(|(i, e)| {
            let mut s = system(effect, e, &mut notes);
            s.parent = parent[i];
            s.inherit_velocity = keep[i];
            if !s.texture.is_empty() && !textures.contains(&s.texture) {
                textures.push(s.texture.clone());
            }
            if !s.mesh.is_empty() && !meshes.contains(&s.mesh) {
                meshes.push(s.mesh.clone());
            }
            s
        })
        .collect();

    UnityEffect {
        format: FORMAT.into(),
        version: VERSION,
        name: effect.name.clone(),
        rotation: rotation_to_unity(effect.rotation()),
        systems,
        textures,
        meshes,
        notes,
    }
}

fn system(effect: &Effect, e: &Emitter, notes: &mut Vec<String>) -> UnitySystem {
    let st = &e.start;
    let f = &e.forces;
    let lc = &e.look;
    let mut note = |text: &str| notes.push(format!("{}: {text}", e.name));

    let (start_on, looping, duration) = match e.when {
        Start::Always => ("Always", effect.repeats, effect.duration),
        Start::TouchWater => {
            note(
                "starts each time the effect touches water. The TerraForge Effect component does this when its object dips below Water height, or call TouchedWater() yourself.",
            );
            ("TouchWater", false, burst_span(e))
        }
        Start::FromOtherEmitter => ("FromOtherEmitter", false, burst_span(e)),
    };

    let (shape_type, radius, thickness, angle, box_size, rot) = match e.shape {
        Shape::Point => ("Sphere", 0.001, 1.0, 0.0, [1.0; 3], [0.0; 3]),
        Shape::Sphere { radius, surface } => (
            "Sphere",
            radius,
            if surface { 0.0 } else { 1.0 },
            0.0,
            [1.0; 3],
            [0.0; 3],
        ),
        Shape::Hemisphere { radius } => {
            ("Hemisphere", radius, 1.0, 0.0, [1.0; 3], [-90.0, 0.0, 0.0])
        }
        Shape::Cone { angle, radius } => (
            "Cone",
            radius.max(0.0001),
            1.0,
            angle,
            [1.0; 3],
            [-90.0, 0.0, 0.0],
        ),
        // Unity's box sends particles along its Z; turned -90° on X that is up,
        // and its Y and Z sizes swap.
        Shape::Box { size } => (
            "Box",
            1.0,
            1.0,
            0.0,
            [size.x, size.z, size.y],
            [-90.0, 0.0, 0.0],
        ),
        Shape::Ring { radius, edge } => (
            "Circle",
            radius,
            if edge { 0.0 } else { 1.0 },
            0.0,
            [1.0; 3],
            [-90.0, 0.0, 0.0],
        ),
        Shape::Line { length } => (
            "SingleSidedEdge",
            length * 0.5,
            1.0,
            0.0,
            [1.0; 3],
            [0.0; 3],
        ),
    };

    let (render_mode, texture, mesh, sheet) = match &lc.kind {
        Look::Sprite(sheet) => {
            let mode = match lc.facing {
                Facing::Camera => "Billboard",
                Facing::Flat => "HorizontalBillboard",
                Facing::AlongMotion => "Stretch",
            };
            if let Picture::File(path) = &sheet.picture
                && !Path::new(path).exists()
            {
                note(&format!(
                    "its picture {path} was not found, so Unity will show a plain square."
                ));
            }
            (
                mode,
                texture_name(&sheet.picture),
                String::new(),
                Some(sheet),
            )
        }
        Look::Mesh(m) => {
            note(
                "shapes tumble around all three axes in Unity, a little differently from the preview.",
            );
            (
                "Mesh",
                String::new(),
                format!("{}.obj", m.file_stem()),
                None,
            )
        }
    };

    if f.wind != 0.0 {
        note(
            "wind needs a Wind Zone in the Unity scene (the TerraForge Weather component can make one).",
        );
    }
    if f.wander != 0.0 {
        note(
            "wandering uses Unity's Noise module, which moves in a similar but not identical pattern.",
        );
    }
    if f.attract.as_ref().is_some_and(|a| a.vanish_at_point) {
        note(
            "Unity's force field pulls particles in but cannot make them vanish at the centre, so they end when their life ends.",
        );
    }
    if !lc.material.is_empty() {
        note(&format!(
            "uses the material \"{}\". The companion looks for a Unity material with that name and uses the plain particle look if there is none.",
            lc.material
        ));
    }
    if e.water.ripple.is_some() {
        note(
            "asks for a ripple where its particles reach the water: TerraForgeEffect.RippleRequested is raised, and the TerraForge water (TerraForgeRipples) gets the ripple when it is in the project.",
        );
    }

    // The mirror flips which way things turn.
    let spin_keys = |v: f32| curve_keys(&e.over_life.spin, -v.to_radians());

    let attract = f.attract.as_ref();
    UnitySystem {
        name: e.name.clone(),
        enabled: e.on,
        start_on: start_on.into(),
        parent: -1,
        duration: duration.max(0.05),
        looping,
        start_lifetime: [st.lifetime.min, st.lifetime.max],
        start_speed: [st.speed.min, st.speed.max],
        start_size: [st.size.min, st.size.max],
        start_rotation: [-st.rotation.max.to_radians(), -st.rotation.min.to_radians()],
        rotation_3d: matches!(lc.kind, Look::Mesh(_)),
        start_color_a: st.colour[0],
        start_color_b: st.colour[1],
        gravity_modifier: f.gravity,
        world_space: e.space == Space::World,
        max_particles: e.max_particles as i32,
        rate_over_time: if e.when == Start::Always {
            e.spawn.rate
        } else {
            0.0
        },
        rate_over_distance: if e.when == Start::Always {
            e.spawn.per_metre
        } else {
            0.0
        },
        bursts: e
            .spawn
            .bursts
            .iter()
            .map(|b| UnityBurst {
                time: if e.when == Start::Always { b.time } else { 0.0 },
                min_count: b.count.min.min(b.count.max) as i32,
                max_count: b.count.max.max(b.count.min) as i32,
                cycle_count: if e.when == Start::Always {
                    b.repeat as i32
                } else {
                    1
                },
                repeat_interval: b.every.max(0.01),
            })
            .collect(),
        shape_type: shape_type.into(),
        radius,
        radius_thickness: thickness,
        angle,
        box_size,
        shape_rotation: rot,
        drag: f.drag,
        wind_multiplier: f.wind,
        noise_strength: f.wander * 0.5,
        noise_frequency: 1.0 / f.wander_size.max(0.05),
        orbital_y: -f.swirl.to_radians(),
        has_force_field: attract.is_some(),
        force_field_position: attract.map_or([0.0; 3], |a| to_unity(a.point)),
        force_field_gravity: attract.map_or(0.0, |a| a.strength),
        force_field_range: attract.map_or(0.0, |a| if a.reach > 0.0 { a.reach } else { 1000.0 }),
        color_keys: colour_keys(&e.over_life.colour),
        size_keys: curve_keys(&e.over_life.size, 1.0),
        spin_min_keys: spin_keys(st.spin.max),
        spin_max_keys: spin_keys(st.spin.min),
        sheet_enabled: sheet.is_some_and(|s| s.frames() > 1),
        tiles_x: sheet.map_or(1, |s| s.columns as i32),
        tiles_y: sheet.map_or(1, |s| s.rows as i32),
        sheet_cycles: sheet.map_or(0.0, |s| s.cycles),
        random_start_frame: sheet.is_some_and(|s| s.random_start),
        render_mode: render_mode.into(),
        length_scale: 1.0,
        velocity_scale: if lc.facing == Facing::AlongMotion {
            lc.stretch
        } else {
            0.0
        },
        texture,
        mesh,
        blend: match lc.blend {
            Blend::Normal => "Alpha",
            Blend::Glow => "Additive",
        }
        .into(),
        material: lc.material.clone(),
        trails_enabled: e.trail.is_some(),
        trail_ratio: e.trail.as_ref().map_or(0.0, |t| {
            (t.lasts / st.lifetime.mean().max(0.01)).clamp(0.0, 1.0)
        }),
        trail_min_vertex_distance: e.trail.as_ref().map_or(0.0, |t| t.step),
        trail_width: e.trail.as_ref().map_or(0.0, |t| t.width),
        trail_keys: e
            .trail
            .as_ref()
            .map_or(Vec::new(), |t| colour_keys(&t.colour)),
        collision_enabled: e.water.notice,
        collision_bounce: e.water.bounce,
        collision_lifetime_loss: if e.water.vanish { 1.0 } else { 0.0 },
        ripple_strength: e.water.ripple.map_or(0.0, |r| r.strength),
        ripple_radius: e.water.ripple.map_or(0.0, |r| r.radius),
        sub_emitters: e
            .sub_emitters
            .iter()
            .map(|s| UnitySub {
                kind: match s.when {
                    SubWhen::Birth => "Birth",
                    SubWhen::Death => "Death",
                    SubWhen::HitWater => "Collision",
                }
                .into(),
                system: s.emitter as i32,
                probability: s.chance,
            })
            .collect(),
        inherit_velocity: 0.0,
    }
}

/// Seconds until the last burst has fired once.
fn burst_span(e: &Emitter) -> f32 {
    e.spawn.bursts.iter().map(|b| b.time).fold(0.0, f32::max) + 0.1
}

/// Write the Unity export into `dir`: the description, pictures, shapes and
/// a short how-to. Returns the files written.
pub fn write(effect: &Effect, dir: &Path) -> Result<Vec<PathBuf>, String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let desc = describe(effect);
    let stem = file_stem(&effect.name);
    let mut written = Vec::new();
    let save = |path: PathBuf, bytes: &[u8], written: &mut Vec<PathBuf>| -> Result<(), String> {
        std::fs::write(&path, bytes).map_err(|e| format!("{}: {e}", path.display()))?;
        written.push(path);
        Ok(())
    };

    let json = serde_json::to_string_pretty(&desc).expect("always turns into JSON");
    save(
        dir.join(format!("{stem}.effect.json")),
        json.as_bytes(),
        &mut written,
    )?;

    for e in &effect.emitters {
        match &e.look.kind {
            Look::Sprite(sheet) => match &sheet.picture {
                Picture::Builtin(s) => {
                    let path = dir.join(format!("{}.png", s.file_stem()));
                    if !path.exists() {
                        write_image(&path, &s.image())?;
                    }
                    written.push(path);
                }
                Picture::File(src) => {
                    let name = texture_name(&sheet.picture);
                    let to = dir.join(&name);
                    if Path::new(src).exists() && Path::new(src) != to {
                        std::fs::copy(src, &to).map_err(|e| format!("{src}: {e}"))?;
                        written.push(to);
                    }
                }
            },
            Look::Mesh(m) => {
                let obj = m.shape().to_obj(m.file_stem());
                save(
                    dir.join(format!("{}.obj", m.file_stem())),
                    obj.as_bytes(),
                    &mut written,
                )?;
            }
        }
    }

    let mut how = format!(
        "TerraForge effect \"{}\" for Unity\n\n\
         1. Put this folder anywhere inside your Unity project's Assets folder.\n\
         2. Install the TerraForge Companion package (unity/com.terraforge.companion).\n\
         3. In Unity, select {stem}.effect.json and choose Assets > TerraForge > Build particle effect.\n\
         \x20  A prefab named {stem} appears next to it. Drag it into a scene, or onto an object such as a stone.\n\n\
         Axes are already turned for Unity (Unity = (-x, y, z)).\n\nNotes:\n",
        effect.name
    );
    for n in &desc.notes {
        how += &format!("- {n}\n");
    }
    save(dir.join("unity-import.txt"), how.as_bytes(), &mut written)?;
    written.sort();
    written.dedup();
    Ok(written)
}

fn write_image(path: &Path, img: &Image) -> Result<(), String> {
    write_png(path, img).map_err(|e| format!("{}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::presets::Preset;

    #[test]
    fn axes_and_rotations_flip_x() {
        assert_eq!(to_unity(Vec3::new(1.0, 2.0, 3.0)), [-1.0, 2.0, 3.0]);
        // A turn of 30° about Y becomes -30° in Unity.
        let q = Quat::from_rotation_y(30f32.to_radians());
        let u = rotation_to_unity(q);
        let back = Quat::from_xyzw(u[0], u[1], u[2], u[3]);
        assert!((back.to_euler(glam::EulerRot::YXZ).0.to_degrees() + 30.0).abs() < 1e-3);
        // Tipping about X stays the same.
        let q = Quat::from_rotation_x(1.0);
        assert_eq!(rotation_to_unity(q), [q.x, q.y, q.z, q.w]);
    }

    #[test]
    fn sparks_map_to_modules() {
        let fx = Preset::Sparks.effect();
        let u = describe(&fx);
        assert_eq!(u.format, FORMAT);
        let s = &u.systems[0];
        assert_eq!(s.shape_type, "Cone");
        assert_eq!(s.shape_rotation, [-90.0, 0.0, 0.0]);
        assert_eq!(s.angle, 35.0);
        assert_eq!(s.render_mode, "Stretch");
        assert_eq!(s.blend, "Additive");
        assert_eq!(s.gravity_modifier, 1.0);
        assert!(s.collision_enabled && s.collision_lifetime_loss == 0.0);
        assert_eq!(s.bursts[0].min_count, 30);
        assert_eq!(s.bursts[0].cycle_count, 1);
        assert_eq!(u.textures, vec!["tf_spark.png".to_string()]);
        assert!(u.notes[0].contains("VFX Graph"));
    }

    #[test]
    fn units_become_unitys() {
        let mut fx = Preset::PortalSwirl.effect();
        fx.emitters[0].start.rotation = crate::Range::new(0.0, 90.0);
        fx.emitters[0].start.spin = crate::Range::new(10.0, 30.0);
        let u = describe(&fx);
        let s = &u.systems[0];
        // Swirl 120°/s turns the other way once mirrored.
        assert!((s.orbital_y + 120f32.to_radians()).abs() < 1e-5);
        assert!((s.start_rotation[0] + std::f32::consts::FRAC_PI_2).abs() < 1e-5);
        assert_eq!(s.start_rotation[1], 0.0);
        assert!(s.spin_min_keys[0].value <= s.spin_max_keys[0].value);
        assert!(s.has_force_field && s.force_field_range > 100.0);
        assert!(!s.world_space);
        // The portal stands up: 90° about X.
        let q = Quat::from_xyzw(u.rotation[0], u.rotation[1], u.rotation[2], u.rotation[3]);
        assert!(
            (q * Vec3::Y).abs_diff_eq(Vec3::Z, 1e-5) || (q * Vec3::Y).abs_diff_eq(-Vec3::Z, 1e-5)
        );
        assert!(u.notes.iter().any(|n| n.contains("vanish")));
    }

    #[test]
    fn trails_use_a_share_of_life() {
        let fx = Preset::MagicTrail.effect();
        let s = &describe(&fx).systems[0];
        assert!(s.trails_enabled);
        assert!((s.trail_ratio - 0.2).abs() < 1e-5, "{}", s.trail_ratio);
        assert_eq!(s.trail_keys.len(), 3);
    }

    #[test]
    fn sub_emitters_sit_under_their_parent() {
        let fx = Preset::Splash.effect();
        let u = describe(&fx);
        assert_eq!(u.systems[1].parent, 0);
        assert_eq!(u.systems[1].start_on, "FromOtherEmitter");
        assert!(!u.systems[1].looping);
        assert_eq!(u.systems[0].sub_emitters[0].kind, "Collision");
        assert_eq!(u.systems[0].sub_emitters[0].system, 1);
        assert!(u.systems[0].ripple_strength > 0.0);
        assert_eq!(u.systems[2].render_mode, "HorizontalBillboard");
    }

    #[test]
    fn skip_effects_wait_for_water() {
        let u = describe(&Preset::SkippingStone.effect());
        let skip = &u.systems[1];
        assert_eq!(skip.start_on, "TouchWater");
        assert_eq!(skip.rate_over_time, 0.0);
        assert!(!skip.looping);
        assert_eq!(skip.bursts[0].cycle_count, 1);
        assert!(u.systems[0].trails_enabled);
        assert!(u.systems[0].trail_keys[0].color[3] > 0.5);
    }

    #[test]
    fn boxes_swap_y_and_z() {
        let mut fx = Effect::default();
        fx.emitters[0].shape = Shape::Box {
            size: Vec3::new(1.0, 2.0, 3.0),
        };
        assert_eq!(describe(&fx).systems[0].box_size, [1.0, 3.0, 2.0]);
    }

    #[test]
    fn gradients_and_curves_keep_their_keys() {
        let fx = Preset::Smoke.effect();
        let s = &describe(&fx).systems[0];
        assert_eq!(s.color_keys.len(), 3);
        assert_eq!(s.size_keys.len(), 2);
        assert!((s.size_keys[0].out_tangent - 1.3).abs() < 1e-5);
        assert_eq!(s.tiles_x, 2);
        assert!(s.sheet_enabled && s.random_start_frame);
    }

    #[test]
    fn a_second_parent_is_noted() {
        let mut fx = Preset::Splash.effect();
        let mut extra = fx.emitters[0].clone();
        extra.name = "More drops".into();
        fx.emitters.push(extra);
        let u = describe(&fx);
        assert!(u.notes.iter().any(|n| n.contains("one parent")));
    }

    #[test]
    fn writes_every_file() {
        let dir = std::env::temp_dir().join(format!("tf_fx_unity_{}", std::process::id()));
        let mut fx = Preset::InkSplatter.effect();
        fx.emitters[2].look.kind = Look::Mesh(ParticleMesh::Shard);
        let files = write(&fx, &dir).unwrap();
        let names: Vec<String> = files
            .iter()
            .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        for want in [
            "Ink_splatter.effect.json",
            "tf_ink_blots.png",
            "tf_shard.obj",
            "unity-import.txt",
        ] {
            assert!(
                names.contains(&want.to_string()),
                "{want} missing: {names:?}"
            );
        }
        let text = std::fs::read_to_string(dir.join("Ink_splatter.effect.json")).unwrap();
        let back: UnityEffect = serde_json::from_str(&text).unwrap();
        assert_eq!(back, describe(&fx));
        assert!(text.contains("\"startOn\"") && text.contains("\"type\": \"Collision\""));
        std::fs::remove_dir_all(&dir).ok();
    }

    /// The Unity companion reads the export with JsonUtility, which silently
    /// skips a field it does not know, so every name must match a C# field.
    #[test]
    fn every_field_has_a_twin_in_the_unity_package() {
        const CS: &str =
            include_str!("../../../unity/com.terraforge.companion/Runtime/Effects/EffectFile.cs");
        fn walk(v: &serde_json::Value, missing: &mut Vec<String>) {
            match v {
                serde_json::Value::Object(map) => {
                    for (key, value) in map {
                        if !CS.contains(&format!(" {key} =")) && !CS.contains(&format!(" {key};")) {
                            missing.push(key.clone());
                        }
                        walk(value, missing);
                    }
                }
                serde_json::Value::Array(items) => items.iter().for_each(|i| walk(i, missing)),
                _ => {}
            }
        }
        let mut missing = Vec::new();
        for preset in Preset::ALL {
            let value = serde_json::to_value(describe(&preset.effect())).unwrap();
            walk(&value, &mut missing);
        }
        missing.sort();
        missing.dedup();
        assert!(missing.is_empty(), "no C# field for {missing:?}");
    }

    /// The ready-made effects ship inside the Unity companion package (EffectPresets~), so its
    /// Effects page can make them without TerraForge. This keeps the copies the same as the
    /// presets here. After changing a preset, write them again with
    /// `TF_WRITE_UNITY_PRESETS=1 cargo test -p tf_fx shipped_unity_presets`.
    #[test]
    fn shipped_unity_presets_match() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../unity/com.terraforge.companion/EffectPresets~");
        let writing = std::env::var_os("TF_WRITE_UNITY_PRESETS").is_some();
        let mut index = Vec::new();
        for p in Preset::ALL {
            let fx = p.effect();
            let folder = file_stem(p.label());
            let dir = root.join(&folder);
            let stem = file_stem(&fx.name);
            index.push(serde_json::json!({
                "label": p.label(),
                "help": p.help(),
                "folder": folder,
                "file": format!("{stem}.effect.json"),
            }));
            if writing {
                write(&fx, &dir).unwrap();
                continue;
            }
            let shipped = std::fs::read_to_string(dir.join(format!("{stem}.effect.json")))
                .unwrap_or_else(|e| {
                    panic!("{folder}: {e}. Write the presets again (see this test).")
                })
                .replace("\r\n", "\n");
            let now = serde_json::to_string_pretty(&describe(&fx)).unwrap();
            assert_eq!(
                shipped, now,
                "The Unity copy of {folder} is out of date. Write the presets again (see this test)."
            );
        }
        let index = serde_json::to_string_pretty(&serde_json::json!({ "presets": index })).unwrap();
        let index_path = root.join("presets.json");
        if writing {
            std::fs::write(&index_path, &index).unwrap();
        } else {
            let shipped = std::fs::read_to_string(&index_path)
                .unwrap()
                .replace("\r\n", "\n");
            assert_eq!(
                shipped, index,
                "presets.json is out of date. Write the presets again."
            );
        }
    }
}
