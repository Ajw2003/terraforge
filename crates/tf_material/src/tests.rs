//! Whole-crate checks: every node turns into shader code that compiles, and
//! the Unity export holds what Unity needs.

use crate::codegen::{self, Lang};
use crate::nodes::{Catalogue, MatNode, Op};
use crate::{CodegenError, ImageUse, Material, SurfaceMode, urp, wgsl};
use tf_graph::{InPin, NodeId, OutPin};

fn wire(m: &mut Material, from: NodeId, pin: usize, to: NodeId, to_pin: usize) {
    m.graph
        .connect(
            OutPin { node: from, pin },
            InPin {
                node: to,
                pin: to_pin,
            },
        )
        .expect("connect");
}

fn check(m: &Material, what: &str) {
    let (src, _) = wgsl::preview_shader(m).unwrap_or_else(|e| panic!("{what}: {}", e.message()));
    if let Err(e) = wgsl::validate(&src) {
        panic!("{what}: WGSL does not compile:\n{e}\n\n{src}");
    }
    let hlsl = urp::urp_shader(m).unwrap_or_else(|e| panic!("{what}: {}", e.message()));
    assert_eq!(
        hlsl.matches('{').count(),
        hlsl.matches('}').count(),
        "{what}: unbalanced braces in the Unity shader"
    );
    assert_eq!(
        hlsl.matches('(').count(),
        hlsl.matches(')').count(),
        "{what}: unbalanced brackets"
    );
}

/// Every node, with every output wired into every material output, makes a
/// shader that compiles. This also covers every type conversion.
#[test]
fn every_node_compiles_into_every_output() {
    for Catalogue { op, .. } in Op::catalogue() {
        let outs = op.outputs().len();
        for pin in 0..outs {
            for target in 0..6 {
                let mut m = Material::new("every node");
                let out = m.output();
                let n = m.graph.add(MatNode::new(op.clone()), [-200.0, 0.0]);
                wire(&mut m, n, pin, out, target);
                check(
                    &m,
                    &format!("{} output {pin} into output {target}", op.title()),
                );
            }
        }
    }
}

/// Feed every node's inputs from each kind of value.
#[test]
fn every_input_takes_every_type() {
    let sources = [
        Op::Number {
            value: 0.3,
            unity_setting: Some("Strength".into()),
        },
        Op::TexturePosition {
            tiling: [2.0, 2.0],
            offset: [0.0, 0.0],
        },
        Op::Colour {
            rgb: [0.2, 0.4, 0.6],
            unity_setting: Some("Tint".into()),
        },
    ];
    for Catalogue { op, .. } in Op::catalogue() {
        let node = MatNode::new(op.clone());
        let (ins, outs) = (op.inputs().len(), op.outputs().len());
        if ins == 0 || outs == 0 {
            continue;
        }
        for source in &sources {
            let mut m = Material::new("inputs");
            let out = m.output();
            let n = m.graph.add(node.clone(), [-200.0, 0.0]);
            let s = m.graph.add(MatNode::new(source.clone()), [-400.0, 0.0]);
            for i in 0..ins {
                wire(&mut m, s, 0, n, i);
            }
            wire(&mut m, n, 0, out, 0);
            check(&m, &format!("{} fed by {}", op.title(), source.title()));
        }
    }
}

fn image(path: &str, usage: ImageUse) -> Op {
    Op::Image {
        path: path.into(),
        usage,
        strength: 1.0,
        unity_name: String::new(),
    }
}

#[test]
fn surface_modes_and_two_sided_compile() {
    for surface in [
        SurfaceMode::Solid,
        SurfaceMode::SeeThrough,
        SurfaceMode::CutOut,
    ] {
        for two_sided in [false, true] {
            let mut m = Material::new("modes");
            m.surface = surface;
            m.two_sided = two_sided;
            let out = m.output();
            let img = m.graph.add(
                MatNode::new(image("a.png", ImageUse::Colour)),
                [-300.0, 0.0],
            );
            let nrm = m.graph.add(
                MatNode::new(image("n.png", ImageUse::NormalMap)),
                [-300.0, 200.0],
            );
            wire(&mut m, img, 0, out, 0);
            wire(&mut m, img, 1, out, 5);
            wire(&mut m, nrm, 0, out, 3);
            check(&m, &format!("{surface:?} two sided {two_sided}"));
            let hlsl = urp::urp_shader(&m).unwrap();
            assert!(hlsl.contains("[Normal][NoScaleOffset]"));
            assert_eq!(hlsl.contains("_Cutoff (\""), surface == SurfaceMode::CutOut);
            assert_eq!(hlsl.contains("Cull Off"), two_sided);
            assert_eq!(
                hlsl.contains("Blend SrcAlpha OneMinusSrcAlpha"),
                surface == SurfaceMode::SeeThrough
            );
        }
    }
}

#[test]
fn unity_shader_has_the_passes_urp_needs() {
    let mut m = Material::new("Mossy rock");
    m.output();
    let hlsl = urp::urp_shader(&m).unwrap();
    assert!(hlsl.contains("\nShader \"TerraForge/Materials/Mossy rock\"\n"));
    for pass in [
        "UniversalForward",
        "ShadowCaster",
        "DepthOnly",
        "DepthNormals",
    ] {
        assert!(
            hlsl.contains(&format!("\"LightMode\" = \"{pass}\"")),
            "missing {pass}"
        );
    }
    assert!(hlsl.contains("CBUFFER_START(UnityPerMaterial)"));
    // The starter colour is a Unity setting, so it shows in the Inspector.
    assert!(hlsl.contains("_Colour (\"Colour\", Color)"), "{hlsl}");
}

#[test]
fn unity_setting_names_never_clash() {
    let mut m = Material::new("names");
    let out = m.output();
    let mut last = None;
    for i in 0..4 {
        let n = m.graph.add(
            MatNode::new(Op::Number {
                value: i as f32,
                unity_setting: Some("Cutoff".into()),
            }),
            [-200.0, i as f32 * 80.0],
        );
        if let Some(prev) = last {
            let add = m.graph.add(
                MatNode::new(Op::Maths(crate::nodes::MathOp::Add)),
                [-100.0, 0.0],
            );
            wire(&mut m, prev, 0, add, 0);
            wire(&mut m, n, 0, add, 1);
            last = Some(add);
        } else {
            last = Some(n);
        }
    }
    wire(&mut m, last.unwrap(), 0, out, 1);
    let (_, settings) = codegen::slots(&m).unwrap();
    let mut names: Vec<_> = settings
        .iter()
        .filter(|s| matches!(s, codegen::UnitySetting::Number { .. }))
        .map(|s| s.property().to_string())
        .collect();
    assert_eq!(names.len(), 4);
    assert!(!names.iter().any(|n| n == "_Cutoff"), "{names:?}");
    names.sort();
    names.dedup();
    assert_eq!(names.len(), 4);
    check(&m, "clashing names");
}

#[test]
fn too_many_images_is_explained() {
    let mut m = Material::new("busy");
    let out = m.output();
    let mut prev = None;
    for i in 0..crate::MAX_IMAGES + 1 {
        let img = m.graph.add(
            MatNode::new(image(&format!("{i}.png"), ImageUse::Colour)),
            [-400.0, i as f32 * 100.0],
        );
        prev = Some(match prev {
            None => img,
            Some(p) => {
                let add = m.graph.add(
                    MatNode::new(Op::Maths(crate::nodes::MathOp::Add)),
                    [-200.0, 0.0],
                );
                wire(&mut m, p, 0, add, 0);
                wire(&mut m, img, 0, add, 1);
                add
            }
        });
    }
    wire(&mut m, prev.unwrap(), 0, out, 0);
    let err = codegen::generate(&m, Lang::Wgsl).unwrap_err();
    assert!(matches!(err, CodegenError::TooManyImages(9)));
    assert!(err.message().contains('8'));
}

#[test]
fn unused_nodes_stay_out_of_the_shader() {
    let mut m = Material::new("tidy");
    m.output();
    m.graph.add(
        MatNode::new(image("loose.png", ImageUse::Colour)),
        [-300.0, 300.0],
    );
    let g = codegen::generate(&m, Lang::Hlsl).unwrap();
    assert!(g.images.is_empty());
}

#[test]
fn export_writes_a_folder_unity_can_use() {
    let dir = std::env::temp_dir().join(format!("tf_material_export_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let pic = dir.join("bark.png");
    image::RgbaImage::from_pixel(4, 4, image::Rgba([120, 80, 40, 255]))
        .save(&pic)
        .unwrap();

    let mut m = Material::new("Old bark");
    let out = m.output();
    let img = m.graph.add(
        MatNode::new(image(pic.to_str().unwrap(), ImageUse::Colour)),
        [-300.0, 0.0],
    );
    let missing = m.graph.add(
        MatNode::new(image(
            dir.join("gone.png").to_str().unwrap(),
            ImageUse::NormalMap,
        )),
        [-300.0, 200.0],
    );
    wire(&mut m, img, 0, out, 0);
    wire(&mut m, missing, 0, out, 3);

    let report = crate::export::export_unity(&m, &dir.join("out")).unwrap();
    let folder = dir.join("out").join("Old_bark");
    assert_eq!(report.folder, folder);
    assert!(folder.join("Textures/bark.png").exists());
    assert!(folder.join("Old_bark.shader").exists());
    assert!(folder.join("README.txt").exists());
    assert_eq!(report.problems.len(), 1, "{:?}", report.problems);
    let json: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(folder.join("Old_bark.tfmaterial.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(json["format"], 1);
    assert_eq!(json["shader"], "TerraForge/Materials/Old bark");
    let textures = json["textures"].as_array().unwrap();
    assert_eq!(textures.len(), 2);
    assert_eq!(textures[0]["file"], "bark.png");
    assert_eq!(textures[0]["srgb"], true);
    assert_eq!(textures[1]["normal_map"], true);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn mip_chain_ends_at_one_pixel_and_keeps_colour() {
    let img = crate::ImageData::solid([200, 100, 50, 255]);
    let big = crate::ImageData {
        width: 8,
        height: 2,
        rgba: img.rgba.repeat(16),
    };
    let levels = crate::preview::mip_chain(&big, true);
    assert_eq!(levels.len(), 4);
    assert_eq!(levels.last().unwrap().len(), 4);
    assert_eq!(&levels[3][..], &[200, 100, 50, 255]);
}

/// Compile the Unity surface function with glslang's HLSL reader when it is
/// installed (`apt install glslang-tools`). Unity's own headers are not
/// available, so the few Unity names the function uses are stubbed.
#[test]
fn unity_surface_function_compiles_with_glslang() {
    let Ok(probe) = std::process::Command::new("glslangValidator")
        .arg("--version")
        .output()
    else {
        eprintln!("glslangValidator not installed; skipped");
        return;
    };
    assert!(probe.status.success());
    let dir = std::env::temp_dir().join(format!("tf_material_hlsl_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut cases = Vec::new();
    for Catalogue { op, .. } in Op::catalogue() {
        for pin in 0..op.outputs().len() {
            let mut m = Material::new("hlsl");
            m.surface = SurfaceMode::CutOut;
            let out = m.output();
            let mut node = MatNode::new(op.clone());
            if let Op::Image { path, .. } = &mut node.op {
                *path = "x.png".into();
            }
            let n = m.graph.add(node, [-200.0, 0.0]);
            let c = m.graph.add(
                MatNode::new(Op::Colour {
                    rgb: [0.1, 0.2, 0.3],
                    unity_setting: Some("Tint".into()),
                }),
                [-400.0, 0.0],
            );
            for i in 0..op.inputs().len() {
                wire(&mut m, c, 0, n, i);
            }
            wire(&mut m, n, pin, out, 0);
            wire(&mut m, n, pin, out, 2);
            wire(&mut m, n, pin, out, 3);
            cases.push((format!("{} {pin}", op.title()), m));
        }
    }
    for (i, (what, m)) in cases.iter().enumerate() {
        let g = codegen::generate(m, Lang::Hlsl).unwrap();
        let mut src = String::from(
            "#define TEXTURE2D(n) Texture2D n\n\
             #define SAMPLER(n) SamplerState n\n\
             #define SAMPLE_TEXTURE2D(t, s, uv) t.Sample(s, uv)\n\
             float4 _Time;\n\
             float3 UnpackNormalScale(float4 p, float s) { float3 n = p.xyz * 2.0 - 1.0; n.xy *= s; return n; }\n",
        );
        for slot in &g.images {
            src += &format!("TEXTURE2D({0}); SAMPLER(sampler{0});\n", slot.property);
        }
        for s in &g.settings {
            match s {
                codegen::UnitySetting::Number { property, .. } => {
                    src += &format!("float {property};\n")
                }
                codegen::UnitySetting::Colour { property, .. } => {
                    src += &format!("float4 {property};\n")
                }
            }
        }
        src += crate::codegen::HLSL_HELPERS;
        src += tf_look::STYLISE_HLSL;
        src += &g.function;
        src += "\nfloat4 main(float4 p : SV_Position) : SV_Target\n{\n    TFSurfaceIn s = (TFSurfaceIn)0;\n    s.uv = p.xy;\n    TFSurface o = tf_material_surface(s);\n    return float4(o.base_color + o.normal + o.emissive, o.opacity + o.metallic + o.roughness);\n}\n";
        let path = dir.join(format!("case{i}.hlsl"));
        std::fs::write(&path, &src).unwrap();
        let run = std::process::Command::new("glslangValidator")
            .args(["-D", "-S", "frag", "-e", "main", "-V", "-o"])
            .arg(dir.join(format!("case{i}.spv")))
            .arg(&path)
            .output()
            .unwrap();
        assert!(
            run.status.success(),
            "{what}: HLSL does not compile:\n{}\n\n{src}",
            String::from_utf8_lossy(&run.stdout)
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn unity_shader_offers_box_projection() {
    let hlsl = urp::urp_shader(&Material::new("boxed")).unwrap();
    assert!(hlsl.contains("[Toggle(_TF_BOX_UV)] _TFBoxUV"));
    assert_eq!(
        hlsl.matches("#pragma shader_feature_local _TF_BOX_UV")
            .count(),
        4
    );
    assert!(hlsl.contains("tf_surface_in(TF_UV(i),"));
    assert!(!hlsl.contains("tf_surface_in(i.uv,"));
}

/// Painted lighting skips Unity's lit model, and painted nodes pull in the
/// shared look helpers only when they are used.
#[test]
fn painted_lighting_and_nodes_reach_unity() {
    use crate::Lighting;
    let plain = urp::urp_shader(&Material::new("plain")).unwrap();
    assert!(plain.contains("UniversalFragmentPBR"));
    assert!(!plain.contains("tfl_toon"));

    let mut m = Material::new("painted");
    m.lighting = Lighting::Painted;
    let out = m.output();
    let toon = m.graph.add(MatNode::new(Op::ToonSteps), [-200.0, 0.0]);
    wire(&mut m, toon, 0, out, 0);
    assert!(codegen::uses_painted_nodes(&m));
    let hlsl = urp::urp_shader(&m).unwrap();
    assert!(hlsl.contains("half4(surface.albedo + surface.emission, 1.0)"));
    assert!(!hlsl.contains("UniversalFragmentPBR(inputData, surface)"));
    assert!(hlsl.contains("float tfl_toon("));
    assert!(hlsl.contains("MainLightRealtimeShadow"));
    check(&m, "painted toon");

    // An unused painted node leaves the helpers out.
    let mut idle = Material::new("idle");
    idle.graph.add(MatNode::new(Op::Hatching), [-200.0, 0.0]);
    assert!(!codegen::uses_painted_nodes(&idle));
}

/// The node previews follow the same maths as the shaders: light bands are
/// flat, and hatching is darker on the shadow side of the preview ball.
#[test]
fn painted_node_previews_follow_the_light() {
    use crate::ImageStore;
    use crate::eval::evaluate;
    let mut m = Material::new("swatch");
    let out = m.output();
    let toon = m.graph.add(MatNode::new(Op::ToonSteps), [-400.0, 0.0]);
    let hatch = m.graph.add(MatNode::new(Op::Hatching), [-400.0, 200.0]);
    wire(&mut m, toon, 0, out, 0);
    wire(&mut m, hatch, 0, out, 1);
    let size = 32;
    let p = evaluate(&m, size, 0.0, &mut ImageStore::default());

    // Three bands by default: nearly every pixel sits on 0, 1/3, 2/3 or 1,
    // with only the soft edges between them.
    let bands = &p[&toon][0].pixels;
    let flat = bands
        .iter()
        .filter(|v| ((v[0] * 3.0) - (v[0] * 3.0).round()).abs() < 0.01)
        .count();
    assert!(
        flat * 10 >= bands.len() * 8,
        "toon steps should be mostly flat bands: {flat} of {}",
        bands.len()
    );

    // Ink (1 = line) averaged over the lit and the shadowed half of the ball.
    let ink = &p[&hatch][0].pixels;
    let avg = |xs: std::ops::Range<usize>| {
        let mut sum = 0.0;
        let mut n = 0.0;
        for y in 8..24 {
            for x in xs.clone() {
                sum += ink[y * size + x][0];
                n += 1.0;
            }
        }
        sum / n
    };
    // The swatch light comes from the upper left.
    let lit = avg(4..12);
    let dark = avg(20..28);
    assert!(
        dark > lit,
        "hatching should be denser in shadow: lit {lit}, dark {dark}"
    );
}
