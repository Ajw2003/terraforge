//! Every built-in guide. Each one is one job of 3 to 8 steps, named for
//! what you make. The rules for writing one are in docs/GUIDES.md; tests in
//! `guide/tests.rs` check the length of each step and that every mode and
//! tool is in a guide, and `guide/runthrough.rs` presses the buttons each
//! guide names and checks every step ticks.

use super::practice;
use super::{Group, GuideDef, Part, Sign, Step, at, with};
use crate::app::{EditorApp, SceneItem, Tool};
use crate::layout::Mode;

/// Whether the open rules link a box titled `from` to a box titled `to`
/// (called `to_name`, unless it is empty). A Logic step ticks when its
/// last link is made, not when its last box is added, so its words stay
/// in view until the links they ask for are there.
fn linked(a: &EditorApp, from: &str, to: &str, to_name: &str) -> bool {
    let Some(b) = a.logic.current() else {
        return false;
    };
    let g = &b.graph;
    let is = |id, title: &str, name: &str| {
        g.node(id).is_some_and(|n| {
            n.kind.op.word().title == title
                && (name.is_empty() || tf_logic::names::same_name(&n.kind.name, name))
        })
    };
    g.links()
        .iter()
        .any(|l| is(l.from.node, from, "") && is(l.to.node, to, to_name))
}

/// Whether the open material's Colour box, linked to Base colour on
/// Material output, has a colour other than the one a new material starts
/// with.
fn colour_picked(a: &EditorApp) -> bool {
    use tf_material::nodes::Op;
    let colour = |g: &tf_material::tf_graph::Graph<tf_material::nodes::MatNode>| {
        g.links().iter().find_map(|l| {
            let to_output =
                l.to.pin == 0 && g.node(l.to.node).is_some_and(|n| n.kind.op == Op::Output);
            match g.node(l.from.node).map(|n| &n.kind.op) {
                Some(Op::Colour { rgb, .. }) if to_output => Some(*rgb),
                _ => None,
            }
        })
    };
    let start = colour(&tf_material::material::Material::new("").graph);
    a.materials
        .library
        .get(a.materials.current)
        .and_then(|e| colour(&e.material.graph))
        .is_some_and(|rgb| Some(rgb) != start)
}

/// Whether the open rules have a box titled `title` called `name`.
fn named(a: &EditorApp, title: &str, name: &str) -> bool {
    a.logic.current().is_some_and(|b| {
        b.graph.nodes().iter().any(|n| {
            n.kind.op.word().title == title && tf_logic::names::same_name(&n.kind.name, name)
        })
    })
}

// ---- Build a world ----------------------------------------------------------

pub const NEW_TERRAIN: GuideDef = GuideDef {
    id: "new_terrain",
    title: "Make a new terrain",
    result: "Ground with hills and valleys, saved in a scene of its own.",
    group: Group::World,
    practice: None,
    steps: &[
        Step {
            name: "Go to Terrain mode",
            how: "Press Terrain in the row of modes. To look around the 3D view, hold the right mouse button and press W A S D to fly.",
            sign: Sign::Mode(Mode::Terrain),
            place: at(Mode::Terrain),
        },
        Step {
            name: "Start flat or with hills",
            how: "Pick Look around in the Tool shelf (key 1). In the Inspector, press New flat terrain or New hilly terrain. Blue shows the new ground. Press Apply at the top of the 3D view to keep it.",
            sign: Sign::Change(Part::Ground, "Made a new"),
            place: with(Mode::Terrain, Tool::Look),
        },
        Step {
            name: "Shape the ground",
            how: "Pick Sculpt ground in the Tool shelf. Raise is picked in the Inspector: hold the left mouse button over the ground and drag to build hills. Lower digs, and Smooth softens. Terrain graph in the Tool shelf builds ground from linked steps instead.",
            sign: Sign::Change(Part::Ground, ""),
            place: with(Mode::Terrain, Tool::Sculpt),
        },
        Step {
            name: "Save the scene",
            how: "Press File in the top bar, then Save scene (Ctrl+S). Give it a name, such as Coin hunt, and save. Everything you make from here on is kept in this one file.",
            sign: Sign::Said("Saved the scene to"),
            place: None,
        },
    ],
};

pub const PAINT_GROUND: GuideDef = GuideDef {
    id: "paint_ground",
    title: "Paint the ground with textures",
    result: "Ground painted with layers such as grass, dirt and rock, plus a layer of your own.",
    group: Group::World,
    practice: Some(&practice::HILLS),
    steps: &[
        Step {
            name: "Pick the paint brush",
            how: "Press Paint and Scatter in the row of modes, then Paint ground in the Tool shelf (key 3).",
            sign: Sign::Tool(Tool::Paint),
            place: with(Mode::PaintScatter, Tool::Paint),
        },
        Step {
            name: "Paint a layer",
            how: "Under Layers in the Inspector, click Dirt. Hold the left mouse button over the ground and drag to paint. To take paint off, hold Shift as you drag.",
            sign: Sign::Change(Part::GroundPaint, "Painted"),
            place: with(Mode::PaintScatter, Tool::Paint),
        },
        Step {
            name: "Add a layer of your own",
            how: "In the Inspector, open New layer, type a name such as Moss in its box and press Add layer. A terrain can have up to 16 layers.",
            sign: Sign::Change(Part::GroundPaint, "Added layer"),
            place: with(Mode::PaintScatter, Tool::Paint),
        },
        Step {
            name: "Choose how it looks",
            how: "In the Inspector, open Chosen layer and click the list beside Looks like. Pick a texture such as Stone, a material, or A picture file... You can undo this.",
            sign: Sign::Change(Part::MaterialUses, ""),
            place: with(Mode::PaintScatter, Tool::Paint),
        },
        Step {
            name: "Let the slopes paint for you",
            how: "In the Inspector, open Whole terrain and press Auto paint by slope. Blue shows the change: press Apply at the top of the 3D view to keep it. Steep ground gets rock, flat ground grass.",
            sign: Sign::Change(Part::GroundPaint, "Auto painted"),
            place: with(Mode::PaintScatter, Tool::Paint),
        },
    ],
};

pub const BRING_IN_HEIGHTMAP: GuideDef = GuideDef {
    id: "bring_in_heightmap",
    title: "Bring in a heightmap",
    result: "Ground shaped from a heightmap picture made in another program, ready to paint and walk on.",
    group: Group::World,
    practice: Some(&practice::HEIGHTMAP),
    steps: &[
        Step {
            name: "Go to Terrain mode",
            how: "Press Terrain in the row of modes.",
            sign: Sign::Mode(Mode::Terrain),
            place: at(Mode::Terrain),
        },
        Step {
            name: "Say how high white is",
            how: "Pick Look around in the Tool shelf (key 1). In the Inspector, open Heightmap files. Set Height of white (m): how high the whitest part of the picture stands, such as 100. Black is 0 m. Then press Next step.",
            sign: Sign::You,
            place: with(Mode::Terrain, Tool::Look),
        },
        Step {
            name: "Bring it in",
            how: "Press Import heightmap (.raw or .png) and pick your picture, or sample-heightmap.png in the practice folder. Press Apply at the top of the 3D view to keep it. You can undo this.",
            sign: Sign::Change(Part::Ground, "Imported"),
            place: at(Mode::Terrain),
        },
        Step {
            name: "Check how big it is",
            how: "The ground gets one point for each pixel, 1 m apart, so a 1025 x 1025 picture makes ground 1 km across. For a bigger world, bring in a bigger picture. Then press Next step.",
            sign: Sign::You,
            place: at(Mode::Terrain),
        },
        Step {
            name: "Walk on it",
            how: "Press Play in the top bar (F5) and walk with W A S D. Press F5 again to stop. Nothing you do while playing changes the ground.",
            sign: Sign::Playing,
            place: None,
        },
    ],
};

pub const LAKE_AND_RIVER: GuideDef = GuideDef {
    id: "lake_and_river",
    title: "Add a lake and a river",
    result: "A lake in a valley and a river running into it, with ripples you can test.",
    group: Group::World,
    practice: Some(&practice::VALLEY),
    steps: &[
        Step {
            name: "Pick Add a lake",
            how: "Press Terrain in the row of modes, then Add a lake in the Tool shelf (key 3).",
            sign: Sign::Tool(Tool::Lake),
            place: with(Mode::Terrain, Tool::Lake),
        },
        Step {
            name: "Fill a valley with water",
            how: "Click low ground in the 3D view. Water fills that hollow to Water depth where you click, set in the Inspector. Press Apply at the top of the 3D view, or Enter. You can undo this.",
            sign: Sign::Change(Part::Water, "Added Lake"),
            place: with(Mode::Terrain, Tool::Lake),
        },
        Step {
            name: "Draw a river into it",
            how: "Pick Draw a river in the Tool shelf (key 4). Click points along the ground from high to low, ending in the lake. Press Apply at the top of the 3D view, or Enter.",
            sign: Sign::Change(Part::Water, "Added River"),
            place: with(Mode::Terrain, Tool::River),
        },
        Step {
            name: "Change how the water looks",
            how: "With Draw a river still picked in the Tool shelf, click Lake 1 in the Scene list on the left. In the Inspector under Presets, press a look such as Clear pond.",
            sign: Sign::Change(Part::Water, "Changed"),
            place: with(Mode::Terrain, Tool::River),
        },
        Step {
            name: "Test the ripples",
            how: "Pick Test ripples in the Tool shelf (key 5) and click the water. Shift+click skips a stone across it. Ripples are only a test, so they never change the scene.",
            sign: Sign::When("ripples are on the water", |a| !a.water.ripples.is_empty()),
            place: with(Mode::Terrain, Tool::Ripple),
        },
    ],
};

pub const SKY_AND_WEATHER: GuideDef = GuideDef {
    id: "sky_and_weather",
    title: "Set the sky and weather",
    result: "A sky, time of day and weather that the plants, water and ground follow.",
    group: Group::World,
    practice: Some(&practice::HILLS),
    steps: &[
        Step {
            name: "Go to Sky and Weather",
            how: "Press Sky and Weather in the row of modes.",
            sign: Sign::Mode(Mode::SkyWeather),
            place: at(Mode::SkyWeather),
        },
        Step {
            name: "Pick the weather",
            how: "In the Inspector, press a preset such as Some clouds or Light rain. The sky changes straight away. You can undo this.",
            sign: Sign::Change(Part::Weather, "Weather preset"),
            place: at(Mode::SkyWeather),
        },
        Step {
            name: "Set the time of day",
            how: "In the Inspector, drag Time of day, or open Time presets and press Sunset.",
            sign: Sign::Change(Part::Weather, ""),
            place: at(Mode::SkyWeather),
        },
        Step {
            name: "Add some wind",
            how: "In the Inspector, open Wind and drag Wind strength. Plants sway and the water gets waves.",
            sign: Sign::Change(Part::Weather, "wind"),
            place: at(Mode::SkyWeather),
        },
    ],
};

pub const PLANT_A_FOREST: GuideDef = GuideDef {
    id: "plant_a_forest",
    title: "Plant a forest",
    result: "Ground covered in plants, with trees and rocks spread over it.",
    group: Group::World,
    practice: Some(&practice::HILLS),
    steps: &[
        Step {
            name: "Pick Paint plants",
            how: "Press Paint and Scatter in the row of modes, then Paint plants in the Tool shelf (key 6).",
            sign: Sign::Tool(Tool::Plants),
            place: with(Mode::PaintScatter, Tool::Plants),
        },
        Step {
            name: "Paint a forest floor",
            how: "Press Pine forest in the Inspector. Hold the left mouse button over the ground and drag. Shift+drag takes plants away.",
            sign: Sign::Change(Part::Plants, ""),
            place: with(Mode::PaintScatter, Tool::Plants),
        },
        Step {
            name: "Scatter trees and rocks",
            how: "Pick Scatter objects in the Tool shelf (key 4). Click Pine tree in the Library on the left, then hold the left mouse button over the ground and drag. Density in the Inspector sets how close.",
            sign: Sign::Change(Part::Objects, "Scattered"),
            place: with(Mode::PaintScatter, Tool::Scatter),
        },
        Step {
            name: "Erase what you don't want",
            how: "Pick Erase objects in the Tool shelf (key 5) and drag over objects to take them away. Ctrl+Z puts them back.",
            sign: Sign::Change(Part::Objects, "Erased"),
            place: with(Mode::PaintScatter, Tool::Erase),
        },
    ],
};

pub const BIOMES: GuideDef = GuideDef {
    id: "biomes",
    title: "Fill a world with biomes",
    result: "Ground covered with plants, objects and paint that fit its height, slope and water, and that follow it when you sculpt.",
    group: Group::World,
    practice: Some(&practice::VALLEY),
    steps: &[
        Step {
            name: "Open the Biomes tool",
            how: "Press Paint and Scatter in the row of modes, then Biomes in the Tool shelf (key 7).",
            sign: Sign::Tool(Tool::Biomes),
            place: with(Mode::PaintScatter, Tool::Biomes),
        },
        Step {
            name: "Add biomes",
            how: "In the Inspector under Ready-made biomes, press Add Meadow valley, then any others you want, such as Add Lake shore. The one higher in the list wins where two fit. You can undo each one.",
            sign: Sign::Change(Part::Biomes, ""),
            place: with(Mode::PaintScatter, Tool::Biomes),
        },
        Step {
            name: "Say where and what",
            how: "Click a biome under Biomes in this scene. Open Where Meadow valley grows: tick Height, Slope, Wetness or Distance from water and set from and to. What Meadow valley places holds its plants, objects and paint.",
            sign: Sign::You,
            place: with(Mode::PaintScatter, Tool::Biomes),
        },
        Step {
            name: "Preview and apply",
            how: "Press Preview the biomes in the Inspector. Blue shows what they add. Press Apply, in the Inspector or at the top of the 3D view, to keep it, or Cancel. Ctrl+Z undoes it in one step.",
            sign: Sign::Change(Part::Biomes, "Applied"),
            place: with(Mode::PaintScatter, Tool::Biomes),
        },
        Step {
            name: "Sculpt and keep it right",
            how: "Tick Keep biomes up to date in the Inspector. Now sculpting or changing water runs the biomes again where the ground changed. What you painted, moved or deleted by hand stays.",
            sign: Sign::You,
            place: with(Mode::PaintScatter, Tool::Biomes),
        },
    ],
};

pub const COPY_THE_WORLD: GuideDef = GuideDef {
    id: "copy_the_world",
    title: "Copy part of the world",
    result: "A piece of ground with its objects, copied and pasted somewhere else, blended into the ground there.",
    group: Group::World,
    practice: Some(&practice::HILLS),
    steps: &[
        Step {
            name: "Pick Select",
            how: "Press Scene in the row of modes, then Select in the Tool shelf (key 2).",
            sign: Sign::Tool(Tool::Select),
            place: with(Mode::Scene, Tool::Select),
        },
        Step {
            name: "Drag a box",
            how: "Hold the left mouse button and drag a box over the ground in the 3D view. Shift+drag adds to what is picked; Ctrl+drag takes away. What a box picks, in the Inspector, chooses ground, things or both.",
            sign: Sign::Change(Part::Selection, "Selected"),
            place: with(Mode::Scene, Tool::Select),
        },
        Step {
            name: "Copy it",
            how: "Press Copy in the Inspector, or Ctrl+C.",
            sign: Sign::Change(Part::Clipboard, "Copied"),
            place: with(Mode::Scene, Tool::Select),
        },
        Step {
            name: "Paste it somewhere else",
            how: "Press Paste in the Inspector (Ctrl+V). A copy follows the mouse: click the ground where it goes. Pasted ground in the Inspector sets how it blends in. You can undo this.",
            sign: Sign::Change(Part::Selection, "Pasted"),
            place: with(Mode::Scene, Tool::Select),
        },
    ],
};

// ---- Models, textures and materials ------------------------------------------

pub const GAME_PROP: GuideDef = GuideDef {
    id: "game_prop",
    title: "Make a game prop",
    result: "A low-poly model with a UV map and materials, checked for problems and ready to use in your game.",
    group: Group::Models,
    practice: None,
    steps: &[
        Step {
            name: "Start from a shape",
            how: "Press Model in the row of modes, then Look around in the Tool shelf (key 1). In the Inspector under Add a shape, pick Cube and press Add. Press F to bring the view to it.",
            sign: Sign::Change(Part::Models, "Added"),
            place: with(Mode::Model, Tool::Look),
        },
        Step {
            name: "Edit the shape",
            how: "Press Edit shape in the Inspector (Tab), then Faces under Pick. Pick Select in the Tool shelf and click the cube's top face. Under Shape tools, press Extrude, set the amount and press Apply. Knife cuts new edges.",
            sign: Sign::Change(Part::Models, "Extruded"),
            place: with(Mode::Model, Tool::Select),
        },
        Step {
            name: "Mirror and round off",
            how: "Press Whole models in the Inspector. Open Modifiers, click Add a modifier... and pick Mirror, so you build one half only. Round edges (Bevel) softens the edges. Modifiers change nothing until you apply them.",
            sign: Sign::Change(Part::Models, "modifier"),
            place: at(Mode::Model),
        },
        Step {
            name: "Give it materials",
            how: "In the Inspector, open Materials, press Add a material slot and click its colour box to pick a colour. Press Edit shape and click faces. Under Shape tools, pick Material 2 in the list beside Give picked faces this material, and press it.",
            sign: Sign::Change(Part::Models, "material of faces"),
            place: at(Mode::Model),
        },
        Step {
            name: "Lay out the UV map",
            how: "In Edit shape, open UV map in the Inspector and press Smart project. The UV map square shows the result and how much it stretches.",
            sign: Sign::Change(Part::Models, "UV"),
            place: at(Mode::Model),
        },
        Step {
            name: "Check it for problems",
            how: "In the Inspector, open Check for problems and press Check this model. It finds holes, flipped faces and doubled points, and says how to fix each one. No problems found means it is ready.",
            sign: Sign::When("Check this model has run", |a| a.models.findings.is_some()),
            place: at(Mode::Model),
        },
    ],
};

pub const GAME_READY: GuideDef = GuideDef {
    id: "game_ready",
    title: "Get your own model game-ready",
    result: "A Library model with detail levels and a clean mesh, placed in your world.",
    group: Group::Models,
    practice: None,
    steps: &[
        Step {
            name: "Pick Prepare models",
            how: "Press Scene in the row of modes, then Prepare models in the Tool shelf (key 3).",
            sign: Sign::Tool(Tool::Prepare),
            place: with(Mode::Scene, Tool::Prepare),
        },
        Step {
            name: "Pick a model",
            how: "Click a model in the Library on the left, such as Boulder. Your own models come from the models folder, or drop a .glb file on the window.",
            sign: Sign::Said("Picked"),
            place: with(Mode::Scene, Tool::Prepare),
        },
        Step {
            name: "Set its detail levels",
            how: "In the Inspector, open Detail levels (LODs) and press Far scenery, which suits rocks and trees seen from afar. Far from the camera, the game then draws a lighter copy. You can undo this.",
            sign: Sign::Change(Part::Library, "Detail levels"),
            place: with(Mode::Scene, Tool::Prepare),
        },
        Step {
            name: "Clean up the mesh",
            how: "In the Inspector, open Clean up the mesh and press Merge close points. Check the preview, then press Apply under it. If there is nothing to fix, it says so: press Close. Then press Next step.",
            sign: Sign::You,
            place: with(Mode::Scene, Tool::Prepare),
        },
        Step {
            name: "Place it in the world",
            how: "Press Paint and Scatter in the row of modes, then Scatter objects in the Tool shelf (key 4). Click the model in the Library on the left and drag over the ground.",
            sign: Sign::Change(Part::Objects, "Scattered"),
            place: with(Mode::PaintScatter, Tool::Scatter),
        },
    ],
};

pub const PAINT_A_TEXTURE: GuideDef = GuideDef {
    id: "paint_a_texture",
    title: "Paint a texture on a model",
    result: "A model painted by hand, with a smart material layer, kept in your scene.",
    group: Group::Models,
    practice: Some(&practice::CUBE),
    steps: &[
        Step {
            name: "Pick Paint texture",
            how: "Press Model in the row of modes and click your model in the In the scene list on the left. Then pick Paint texture in the Tool shelf (key 7).",
            sign: Sign::Tool(Tool::PaintTexture),
            place: with(Mode::Model, Tool::PaintTexture),
        },
        Step {
            name: "Start painting",
            how: "In the Inspector, pick 1024 for the picture size, then press Start painting. A model with no UV map yet asks you to press Unwrap UVs now first.",
            sign: Sign::Change(Part::Painting, "Started painting"),
            place: with(Mode::Model, Tool::PaintTexture),
        },
        Step {
            name: "Paint on it",
            how: "In the Inspector, pick Soft round, then hold the left mouse button over the model and drag. Tick Left-right to paint both sides at once.",
            sign: Sign::Change(Part::Painting, "on"),
            place: with(Mode::Model, Tool::PaintTexture),
        },
        Step {
            name: "Add a smart material",
            how: "In the Inspector, open Layers, pick Mossy rock in the smart materials list and press Add smart material. It settles into corners and edges by itself.",
            sign: Sign::Change(Part::Painting, "smart material"),
            place: with(Mode::Model, Tool::PaintTexture),
        },
        Step {
            name: "Save the scene",
            how: "Press File in the top bar, then Save scene (Ctrl+S). The painting is kept in the scene, so the model looks painted in Play and in your built game.",
            sign: Sign::Said("Saved the scene to"),
            place: None,
        },
    ],
};

pub const TEXTURE_FROM_BOXES: GuideDef = GuideDef {
    id: "texture_from_boxes",
    title: "Make a texture from boxes",
    result: "A seamless texture built from linked boxes, turned into a material you can use.",
    group: Group::Models,
    practice: None,
    steps: &[
        Step {
            name: "Open the texture maker",
            how: "Press Materials in the row of modes, then Textures at the top of the middle of the window.",
            sign: Sign::When("the Textures page is open", |a| {
                a.mode == Mode::Materials && a.textures.open
            }),
            place: at(Mode::Materials),
        },
        Step {
            name: "Start from a preset",
            how: "Under Start from a preset on the left, press Stone. Its boxes fill the middle. You can undo this.",
            sign: Sign::Change(Part::Textures, "preset"),
            place: at(Mode::Materials),
        },
        Step {
            name: "Add a box",
            how: "Under Add node, on the far left, press Noise. The new box lands in the middle and is picked, so its settings are in the Inspector.",
            sign: Sign::Change(Part::Textures, "Added"),
            place: at(Mode::Materials),
        },
        Step {
            name: "Change it",
            how: "In the Inspector, drag Detail and watch the box's picture change. To use it, drag from its right dot to a left dot on another box.",
            sign: Sign::Change(Part::Textures, "Changed"),
            place: at(Mode::Materials),
        },
        Step {
            name: "Use it",
            how: "In the Inspector, open Use it and press Make a material from this. The new material is in Materials mode, ready to put on a model or a ground layer.",
            sign: Sign::Change(Part::Materials, "from a texture"),
            place: at(Mode::Materials),
        },
    ],
};

pub const MAKE_A_MATERIAL: GuideDef = GuideDef {
    id: "make_a_material",
    title: "Make a material",
    result: "A material of your own, used on a Library object or a ground layer.",
    group: Group::Models,
    practice: None,
    steps: &[
        Step {
            name: "Go to Materials",
            how: "Press Materials in the row of modes. If the texture maker shows, press Materials at the top of the middle of the window.",
            sign: Sign::When("the Materials page is open", |a| {
                a.mode == Mode::Materials && !a.textures.open
            }),
            place: at(Mode::Materials),
        },
        Step {
            name: "Make a new one",
            how: "Press New material in the list on the left. You can undo this.",
            sign: Sign::Change(Part::Materials, "Made material"),
            place: at(Mode::Materials),
        },
        Step {
            name: "Give it a colour",
            how: "A new material starts with a Colour box linked to Base colour on Material output. Click the Colour box in the middle, then in the Inspector click the colour under Colour and pick one.",
            sign: Sign::When("the Colour box has a colour of its own", colour_picked),
            place: at(Mode::Materials),
        },
        Step {
            name: "Use it on something",
            how: "In the Inspector, open Use this material on and tick an object, such as Boulder, or a ground layer.",
            sign: Sign::Change(Part::MaterialUses, "Used"),
            place: at(Mode::Materials),
        },
    ],
};

// ---- Characters and animation -------------------------------------------------

pub const RIG_A_CHARACTER: GuideDef = GuideDef {
    id: "rig_a_character",
    title: "Rig and animate a character",
    result: "A character with a skeleton, a pose and a clip of its own. The Rigging steps in Characters mode show each part.",
    group: Group::Characters,
    practice: None,
    steps: &[
        Step {
            name: "Go to Characters and Rigging",
            how: "Press Characters and Rigging in the row of modes. Its Rigging steps sit where this guide is, and this guide's step stays on top.",
            sign: Sign::Mode(Mode::Characters),
            place: at(Mode::Characters),
        },
        Step {
            name: "Bring in a character",
            how: "In the Inspector, press Practice person, or bring in your own model. Then press Next step in the Rigging steps, under this guide, until Pick the body type.",
            sign: Sign::Change(Part::Characters, "Brought in"),
            place: at(Mode::Characters),
        },
        Step {
            name: "Place the joint markers",
            how: "In the Inspector, press Place joint markers. Drag any dot that sits wrong with Move joint markers in the Tool shelf. For extra heads, wings or legs, Add joints adds a joint where you click.",
            sign: Sign::Change(Part::Characters, "joint markers"),
            place: with(Mode::Characters, Tool::Markers),
        },
        Step {
            name: "Make the skeleton",
            how: "In the Rigging steps, press Next step. Then, in the Inspector, press Make skeleton and skin, then Make this skeleton.",
            sign: Sign::Change(Part::Characters, "skeleton"),
            place: at(Mode::Characters),
        },
        Step {
            name: "Try a pose",
            how: "In the Rigging steps, press Next step. In the Inspector, open Ready-made poses, pick Waving and press Use this pose. Pose bones in the Tool shelf lets you drag bones yourself.",
            sign: Sign::Change(Part::Characters, "Posed"),
            place: with(Mode::Characters, Tool::Pose),
        },
        Step {
            name: "Make a clip",
            how: "In the Rigging steps, press Next step, then New clip from the pose in the Inspector. Play shows it moving. Pick Third-person next to Play in the top bar to walk as this character.",
            sign: Sign::Change(Part::Characters, "clip"),
            place: at(Mode::Characters),
        },
    ],
};

pub const SHORT_SHOT: GuideDef = GuideDef {
    id: "short_shot",
    title: "Make a short shot",
    result: "A video of a camera shot over your scene, saved as a movie file.",
    group: Group::Characters,
    practice: Some(&practice::HILLS),
    steps: &[
        Step {
            name: "Go to Animate mode",
            how: "Press Animate in the row of modes. The Timeline appears at the bottom with play controls and tracks.",
            sign: Sign::Mode(Mode::Animate),
            place: at(Mode::Animate),
        },
        Step {
            name: "Start with a preset",
            how: "In the Inspector, press Slow push in, Turn around the middle or Character walks across. You can undo it.",
            sign: Sign::Change(Part::Timeline, ""),
            place: at(Mode::Animate),
        },
        Step {
            name: "Watch it",
            how: "Press Play on the Timeline at the bottom, or Space. Press Shot camera, beside Look through on the Timeline, to see what the movie shows.",
            sign: Sign::When("the Timeline plays", |a| a.tl.play.playing),
            place: at(Mode::Animate),
        },
        Step {
            name: "Change the camera",
            how: "Drag along the Timeline's seconds to move the play head. Fly the view where you want it (right mouse and W A S D), then press Key camera from this view in the Inspector, or K.",
            sign: Sign::Change(Part::Timeline, "Keyed"),
            place: at(Mode::Animate),
        },
        Step {
            name: "Render the movie",
            how: "In the Inspector, open Render out, pick a size and Video, then press Render movie. The bottom bar says where the file went. Then press Next step.",
            sign: Sign::You,
            place: at(Mode::Animate),
        },
    ],
};

// ---- Make a game ----------------------------------------------------------------

pub const WALK_AROUND: GuideDef = GuideDef {
    id: "walk_around",
    title: "Walk around your world",
    result: "Your scene played as a game: walking, jumping and pushing things, with nothing in it changed.",
    group: Group::Game,
    practice: Some(&practice::HILLS),
    steps: &[
        Step {
            name: "Choose how to play",
            how: "Next to Play in the top bar, click the list and pick First-person, Third-person or Free camera. Third-person plays as the scene's character, or a practice person. Then press Next step.",
            sign: Sign::You,
            place: None,
        },
        Step {
            name: "Press Play",
            how: "Press Play in the top bar, or F5. Walk with W A S D and the mouse, and jump with Space. Whatever moves while you play is put back when you stop.",
            sign: Sign::Playing,
            place: None,
        },
        Step {
            name: "Stop playing",
            how: "Press F5 or Esc, or Stop in the top bar. Everything is back as it was.",
            sign: Sign::When("Play stops", |a| !a.playing()),
            place: None,
        },
    ],
};

pub const FALL_AND_ROLL: GuideDef = GuideDef {
    id: "fall_and_roll",
    title: "Make things fall and roll",
    result: "A ball that falls and rolls down the hill when you press Play.",
    group: Group::Game,
    practice: Some(&practice::HILLS),
    steps: &[
        Step {
            name: "Add a ball",
            how: "Press Model in the row of modes, then Look around in the Tool shelf (key 1). In the Inspector under Add a shape, pick Ball (rings) and press Add. Press F to bring the view to it.",
            sign: Sign::Change(Part::Models, "Added"),
            place: with(Mode::Model, Tool::Look),
        },
        Step {
            name: "Lift it up",
            how: "Pick Move in the Tool shelf (W) and drag the green arrow up in the 3D view, so the ball starts in the air. Turn, Resize, and Move, turn and resize work the same way.",
            sign: Sign::Change(Part::Models, ""),
            place: with(Mode::Model, Tool::Move),
        },
        Step {
            name: "Let physics move it",
            how: "In the Inspector, open Physics and press Pushed by physics. Show shapes draws the shape it bumps with.",
            sign: Sign::Change(Part::Physics, "Changed physics"),
            place: at(Mode::Model),
        },
        Step {
            name: "Play it",
            how: "Press Play in the top bar (F5). The ball falls and rolls down the slope. Press F5 again to stop; it goes back to where it was.",
            sign: Sign::Playing,
            place: None,
        },
    ],
};

pub const CHOOSE_PLAYER: GuideDef = GuideDef {
    id: "choose_player",
    title: "Choose your player",
    result: "A ready-to-walk character that you walk as, standing where your game starts.",
    group: Group::Game,
    practice: Some(&practice::HILLS),
    steps: &[
        Step {
            name: "Pick Third-person",
            how: "Next to Play in the top bar, click the list and pick Third-person: you walk as your character, with the camera behind it. First-person and Free camera are the other ways to play.",
            sign: Sign::When("Third-person is picked", |a| {
                a.play.player.kind == tf_play::PlayerKind::ThirdPerson
            }),
            place: None,
        },
        Step {
            name: "Bring in a ready-to-walk person",
            how: "Press Characters and Rigging in the row of modes, then Ready-to-walk person at the top of the Inspector. It has a skeleton already, so it walks. A scene has one character, and it is the player.",
            sign: Sign::Change(Part::Characters, "Brought in"),
            place: at(Mode::Characters),
        },
        Step {
            name: "Move it to the start",
            how: "Press Model in the row of modes and click Ready-to-walk person in the In the scene list on the left. Pick Move in the Tool shelf (W) and drag the arrows to where the game starts.",
            sign: Sign::Change(Part::Characters, "Moved"),
            place: with(Mode::Model, Tool::Move),
        },
        Step {
            name: "Walk around",
            how: "Press Play (F5). Walk with W A S D, turn with the mouse and jump with Space. Whatever moves while you play is put back when you stop.",
            sign: Sign::Playing,
            place: None,
        },
        Step {
            name: "Stop playing",
            how: "Press F5 or Esc, or Stop in the top bar. Everything is back as it was.",
            sign: Sign::When("Play stops", |a| !a.playing()),
            place: None,
        },
    ],
};

pub const MAKE_A_COIN: GuideDef = GuideDef {
    id: "make_a_coin",
    title: "Make a coin",
    result: "A flat gold coin called Coin that the player can walk through.",
    group: Group::Game,
    practice: Some(&practice::HILLS),
    steps: &[
        Step {
            name: "Add a cylinder",
            how: "Press Model in the row of modes, then Look around in the Tool shelf (key 1). In the Inspector under Add a shape, pick Cylinder and press Add. Press F to bring the view to it.",
            sign: Sign::Change(Part::Models, "Added"),
            place: with(Mode::Model, Tool::Look),
        },
        Step {
            name: "Squash it into a coin",
            how: "Pick Resize in the Tool shelf (R) and drag the green handle down until the cylinder is thin, like a coin. Then pick Move (W) and drag it a few steps away from your player, a little off the ground.",
            sign: Sign::Change(Part::Models, ""),
            place: with(Mode::Model, Tool::Resize),
        },
        Step {
            name: "Make it gold",
            how: "In the Inspector, open Materials, click the colour box beside Material and pick a gold yellow. The coin changes colour straight away.",
            sign: Sign::When("the coin has a colour of its own", |a| {
                a.models.doc.active_model().is_some_and(|m| {
                    m.mesh
                        .materials
                        .iter()
                        .any(|s| s.color != tf_model::MaterialSlot::default().color)
                })
            }),
            place: at(Mode::Model),
        },
        Step {
            name: "Name it Coin",
            how: "In the Inspector, type Coin in the Name box near the top. Logic mode lists it as Model: Coin, so you can find it to give it rules.",
            sign: Sign::When("a model is called Coin", |a| {
                a.models.doc.list.models.iter().any(|m| m.name == "Coin")
            }),
            place: at(Mode::Model),
        },
        Step {
            name: "Let the player pass through",
            how: "In the Inspector, open Physics and tick Trigger zone. The player walks through it instead of bumping into it, and its rules hear when something enters.",
            sign: Sign::Change(Part::Physics, ""),
            place: at(Mode::Model),
        },
    ],
};

pub const COIN_NOTICE: GuideDef = GuideDef {
    id: "coin_notice",
    title: "Coin 1: notice the player",
    result: "Game rules on the coin that ask, when something touches it, whether it is the player.",
    group: Group::Game,
    practice: Some(&practice::COIN),
    steps: &[
        Step {
            name: "Give the coin rules",
            how: "Press Logic in the row of modes. In Logic list on the left, pick Model: Coin under Game rules on, then press Add a behaviour. Rules on a model go with it, so copies of the coin get them too.",
            sign: Sign::Change(Part::Logic, "Added Rules"),
            place: at(Mode::Logic),
        },
        Step {
            name: "Add a When something enters box",
            how: "Press Boxes on the left, then When something enters. A box with that title shows on the canvas.",
            sign: Sign::When("there is a When something enters box", |a| {
                has_box(a, "When something enters")
            }),
            place: at(Mode::Logic),
        },
        Step {
            name: "Add an If box",
            how: "Type if in Search boxes, at the top of Boxes on the left, then press If.",
            sign: Sign::When("there is an If box", |a| has_box(a, "If")),
            place: at(Mode::Logic),
        },
        Step {
            name: "Add an Is the player box",
            how: "Type is the player in Search boxes, then press Is the player.",
            sign: Sign::When("there is an Is the player box", |a| {
                has_box(a, "Is the player")
            }),
            place: at(Mode::Logic),
        },
        Step {
            name: "Link Then to Go",
            how: "Press Tidy up above the canvas. Drag from the Then dot on When something enters to the Go dot on If.",
            sign: Sign::When("When something enters is linked to If", |a| {
                linked(a, "When something enters", "If", "")
            }),
            place: at(Mode::Logic),
        },
        Step {
            name: "Link who touched it",
            how: "Drag from Other on When something enters to Thing on Is the player. Then drag from Yes or no on Is the player to Is it so on If.",
            sign: Sign::When("Other goes to Is the player, and its answer to If", |a| {
                linked(a, "When something enters", "Is the player", "")
                    && linked(a, "Is the player", "If", "")
            }),
            place: at(Mode::Logic),
        },
    ],
};

pub const COIN_GOES: GuideDef = GuideDef {
    id: "coin_goes",
    title: "Coin 2: a sound, then the coin goes",
    result: "When the player touches the coin, it plays the Coin sound, sends a Coin message and takes itself out of the game.",
    group: Group::Game,
    practice: Some(&practice::COIN_NOTICES),
    steps: &[
        Step {
            name: "Open the coin's rules",
            how: "Press Logic in the row of modes, then Logic list on the left. Pick Model: Coin (1) in the Game rules on list: (1) is its one behaviour. Its rules open on the canvas.",
            sign: Sign::When("the coin's rules are open in Logic mode", |a| {
                rules_shown(a, "Coin")
            }),
            place: None,
        },
        Step {
            name: "Add a Play a sound box",
            how: "Press Boxes on the left. Type play a sound in Search boxes, then press Play a sound.",
            sign: Sign::When("there is a Play a sound box", |a| {
                has_box(a, "Play a sound")
            }),
            place: at(Mode::Logic),
        },
        Step {
            name: "Link Yes to Go",
            how: "Press Tidy up above the canvas. Drag from the Yes dot on If to the Go dot on Play a sound.",
            sign: Sign::When("If is linked to Play a sound", |a| {
                linked(a, "If", "Play a sound", "")
            }),
            place: at(Mode::Logic),
        },
        Step {
            name: "Pick the Coin sound",
            how: "Click the title of the Play a sound box. In the Inspector on the right, pick Coin in the Sound list: the sound from Make a sound.",
            sign: Sign::When("Play a sound plays Coin", |a| {
                named(a, "Play a sound", "Coin")
            }),
            place: at(Mode::Logic),
        },
        Step {
            name: "Add a Send message box",
            how: "Type send message in Search boxes, then press Send message.",
            sign: Sign::When("there is a Send message box", |a| {
                has_box(a, "Send message")
            }),
            place: at(Mode::Logic),
        },
        Step {
            name: "Add a Destroy box",
            how: "Type destroy in Search boxes, then press Destroy.",
            sign: Sign::When("there is a Destroy box", |a| has_box(a, "Destroy")),
            place: at(Mode::Logic),
        },
        Step {
            name: "Link them in turn",
            how: "Press Tidy up. Drag from Then on Play a sound to Go on Send message. Then drag from Then on Send message to Go on Destroy.",
            sign: Sign::When(
                "Play a sound, Send message and Destroy are linked in turn",
                |a| {
                    linked(a, "Play a sound", "Send message", "")
                        && linked(a, "Send message", "Destroy", "")
                },
            ),
            place: at(Mode::Logic),
        },
        Step {
            name: "Name the message Coin",
            how: "Click the title of the Send message box. In the Inspector, pick New message... in the Message list, and type Coin in Message name.",
            sign: Sign::When("Send message sends Coin", |a| {
                named(a, "Send message", "Coin")
            }),
            place: at(Mode::Logic),
        },
    ],
};

pub const COIN_COUNT: GuideDef = GuideDef {
    id: "coin_count",
    title: "Coin 3: count each coin",
    result: "Rules on the whole scene that add 1 to Score each time a coin sends its Coin message.",
    group: Group::Game,
    practice: Some(&practice::COIN_GOES),
    steps: &[
        Step {
            name: "Give the scene rules",
            how: "Press Logic list on the left, pick The whole scene under Game rules on, and press Add a behaviour. The scene's rules keep one score for every coin.",
            sign: Sign::Change(Part::Logic, "Added Rules"),
            place: at(Mode::Logic),
        },
        Step {
            name: "Add a When a message arrives box",
            how: "Press Boxes on the left, then When a message arrives.",
            sign: Sign::When("there is a When a message arrives box", |a| {
                has_box(a, "When a message arrives")
            }),
            place: at(Mode::Logic),
        },
        Step {
            name: "Pick the Coin message",
            how: "Click the title of the When a message arrives box. In the Inspector on the right, pick Coin in the Message list: the message each coin sends.",
            sign: Sign::When("When a message arrives listens for Coin", |a| {
                named(a, "When a message arrives", "Coin")
            }),
            place: at(Mode::Logic),
        },
        Step {
            name: "Add a Change variable box",
            how: "Type change variable in Search boxes, then press Change variable. It adds 1 to Score, as its two settings in the Inspector say.",
            sign: Sign::When("there is a Change variable box", |a| {
                has_box(a, "Change variable")
            }),
            place: at(Mode::Logic),
        },
        Step {
            name: "Link Then to Go",
            how: "Press Tidy up above the canvas. Drag from the Then dot on When a message arrives to the Go dot on Change variable.",
            sign: Sign::When("a Coin message is linked to Change variable", |a| {
                linked(a, "When a message arrives", "Change variable", "")
            }),
            place: at(Mode::Logic),
        },
        Step {
            name: "Try it",
            how: "Press Play in the top bar (F5) and walk into the coin with W A S D. You hear it and it goes. Make a main menu and a HUD puts the score on screen.",
            sign: Sign::Playing,
            place: None,
        },
    ],
};

pub const WIN_SCREENS: GuideDef = GuideDef {
    id: "win_screens",
    title: "Win 1: a You win and a Time's up screen",
    result: "Two message screens, You win and Time's up, for the game to show at the end.",
    group: Group::Game,
    practice: Some(&practice::COIN_GAME),
    steps: &[
        Step {
            name: "Open Menus and HUD",
            how: "Press Menus and HUD in the row of modes at the top. Your main menu and HUD are in the Screens list on the left.",
            sign: Sign::When("Menus and HUD is open", |a| a.mode == Mode::GameUi),
            place: at(Mode::GameUi),
        },
        Step {
            name: "Add a Message screen",
            how: "Under Screens on the left, press Add a ready-made screen, then Message. A screen called Message joins the list.",
            sign: Sign::When("there is a Message screen", |a| {
                screen_named(a, "Message") || screen_named(a, "You win")
            }),
            place: at(Mode::GameUi),
        },
        Step {
            name: "Name it You win",
            how: "In the Inspector on the right, click the screen's name, the box at the top that says Message, and type You win.",
            sign: Sign::When("there is a screen called You win", |a| {
                screen_named(a, "You win")
            }),
            place: at(Mode::GameUi),
        },
        Step {
            name: "Add one more Message screen",
            how: "Press Add a ready-made screen, then Message, again.",
            sign: Sign::When("there is a second Message screen", |a| {
                screen_named(a, "Message") || screen_named(a, "Time's up")
            }),
            place: at(Mode::GameUi),
        },
        Step {
            name: "Name it Time's up",
            how: "In the Inspector, click the screen's name at the top and type Time's up.",
            sign: Sign::When("there are screens called You win and Time's up", |a| {
                screen_named(a, "You win") && screen_named(a, "Time's up")
            }),
            place: at(Mode::GameUi),
        },
        Step {
            name: "Change what it says",
            how: "Under On this screen on the left, press Text: Title. In the Inspector, under What it says (open it if it's closed), change You win! to Time's up.",
            sign: Sign::When("the Time's up screen says Time's up", |a| {
                screen_says(a, "Time's up", "Time's up")
            }),
            place: at(Mode::GameUi),
        },
    ],
};

pub const WIN_AT_FIVE: GuideDef = GuideDef {
    id: "win_at_five",
    title: "Win 2: check the score is 5",
    result: "Scene rules that ask, each time a coin adds to the score, whether Score is at least 5.",
    group: Group::Game,
    practice: Some(&practice::WIN_SCREENS),
    steps: &[
        Step {
            name: "Open the scene's rules",
            how: "Press Logic in the row of modes, then Logic list on the left. Pick The whole scene (1) in the Game rules on list: (1) is its one behaviour, the one that counts coins.",
            sign: Sign::When("the whole scene's rules are open in Logic mode", |a| {
                scene_rules_shown(a)
            }),
            place: None,
        },
        Step {
            name: "Add an If box",
            how: "Press Boxes on the left. Type if in Search boxes, then press If.",
            sign: Sign::When("there is an If box", |a| has_box(a, "If")),
            place: at(Mode::Logic),
        },
        Step {
            name: "Link Then to Go",
            how: "Press Tidy up above the canvas. Drag from the Then dot on Change variable to the Go dot on If.",
            sign: Sign::When("Change variable is linked to If", |a| {
                linked(a, "Change variable", "If", "")
            }),
            place: at(Mode::Logic),
        },
        Step {
            name: "Add a Variable box",
            how: "Type variable in Search boxes, then press Variable. It reads Score, the number the coins add to.",
            sign: Sign::When("there is a Variable box", |a| has_box(a, "Variable")),
            place: at(Mode::Logic),
        },
        Step {
            name: "Add an Is at least box",
            how: "Type is at least in Search boxes, then press Is at least.",
            sign: Sign::When("there is an Is at least box", |a| has_box(a, "Is at least")),
            place: at(Mode::Logic),
        },
        Step {
            name: "Link the score to If",
            how: "Press Tidy up. Drag from Value on Variable to A on Is at least. Then drag from Result on Is at least to Is it so on If.",
            sign: Sign::When("Variable goes to Is at least, and its answer to If", |a| {
                linked(a, "Variable", "Is at least", "") && linked(a, "Is at least", "If", "")
            }),
            place: at(Mode::Logic),
        },
        Step {
            name: "Ask for 5",
            how: "Click the title of the Is at least box. In the Inspector on the right, type 5 in B.",
            sign: Sign::When("Is at least asks for 5", |a| {
                typed(a, "Is at least", 1, 5.0)
            }),
            place: at(Mode::Logic),
        },
    ],
};

pub const WIN_SHOWN: GuideDef = GuideDef {
    id: "win_shown",
    title: "Win 3: show You win, and start a clock",
    result: "You win shows at five coins, and pressing Play on the menu starts a 60 second clock.",
    group: Group::Game,
    practice: Some(&practice::WIN_AT_FIVE),
    steps: &[
        Step {
            name: "Open the scene's rules",
            how: "Press Logic in the row of modes, then Logic list on the left. Pick The whole scene (1) in the Game rules on list: (1) is its one behaviour, the one that counts coins.",
            sign: Sign::When("the whole scene's rules are open in Logic mode", |a| {
                scene_rules_shown(a)
            }),
            place: None,
        },
        Step {
            name: "Add a Show screen box",
            how: "Press Boxes on the left. Type show screen in Search boxes, then press Show screen.",
            sign: Sign::When("there is a Show screen box", |a| has_box(a, "Show screen")),
            place: at(Mode::Logic),
        },
        Step {
            name: "Link Yes to Go",
            how: "Press Tidy up above the canvas. Drag from the Yes dot on If to the Go dot on Show screen.",
            sign: Sign::When("If is linked to Show screen", |a| {
                linked(a, "If", "Show screen", "")
            }),
            place: at(Mode::Logic),
        },
        Step {
            name: "Pick You win",
            how: "Click the title of the Show screen box. In the Inspector, pick You win in the Screen list.",
            sign: Sign::When("If shows You win", |a| {
                linked(a, "If", "Show screen", "You win")
            }),
            place: at(Mode::Logic),
        },
        Step {
            name: "Add a Start timer box",
            how: "Type start timer in Search boxes, then press Start timer.",
            sign: Sign::When("there is a Start timer box", |a| has_box(a, "Start timer")),
            place: at(Mode::Logic),
        },
        Step {
            name: "Start it with the score",
            how: "Press Tidy up. Drag from Then on Set variable to Go on Start timer. Set variable sets Score to 0 when the player presses Play on the menu, so the clock starts then too.",
            sign: Sign::When("Set variable is linked to Start timer", |a| {
                linked(a, "Set variable", "Start timer", "")
            }),
            place: at(Mode::Logic),
        },
        Step {
            name: "Make it 60 seconds",
            how: "Click the title of the Start timer box. In the Inspector, type 60 in Seconds.",
            sign: Sign::When("the clock runs 60 seconds", |a| {
                typed(a, "Start timer", 1, 60.0)
            }),
            place: at(Mode::Logic),
        },
    ],
};

pub const WIN_LOSE: GuideDef = GuideDef {
    id: "win_lose",
    title: "Win 4: lose when the clock ends, then play",
    result: "Time's up shows when the 60 second clock runs out.",
    group: Group::Game,
    practice: Some(&practice::WIN_SHOWN),
    steps: &[
        Step {
            name: "Open the scene's rules",
            how: "Press Logic in the row of modes, then Logic list on the left. Pick The whole scene (1) in the Game rules on list: (1) is its one behaviour, the one that counts coins.",
            sign: Sign::When("the whole scene's rules are open in Logic mode", |a| {
                scene_rules_shown(a)
            }),
            place: None,
        },
        Step {
            name: "Add a When a timer ends box",
            how: "Press Boxes on the left. Type timer ends in Search boxes, then press When a timer ends. It listens to the timer called Timer, the one Start timer starts.",
            sign: Sign::When("there is a When a timer ends box", |a| {
                has_box(a, "When a timer ends")
            }),
            place: at(Mode::Logic),
        },
        Step {
            name: "Add another Show screen box",
            how: "Type show screen in Search boxes, then press Show screen.",
            sign: Sign::When("there are two Show screen boxes", |a| {
                boxes_titled(a, "Show screen") >= 2
            }),
            place: at(Mode::Logic),
        },
        Step {
            name: "Link Then to Go",
            how: "Press Tidy up. Drag from Then on When a timer ends to Go on the new Show screen.",
            sign: Sign::When("When a timer ends is linked to Show screen", |a| {
                linked(a, "When a timer ends", "Show screen", "")
            }),
            place: at(Mode::Logic),
        },
        Step {
            name: "Pick Time's up",
            how: "Click the title of the new Show screen box. In the Inspector, pick Time's up in the Screen list.",
            sign: Sign::When("When a timer ends shows Time's up", |a| {
                linked(a, "When a timer ends", "Show screen", "Time's up")
            }),
            place: at(Mode::Logic),
        },
        Step {
            name: "Try both",
            how: "Press Play in the top bar (F5), then Play on the menu, and wait 60 seconds: Time's up shows. You win waits for five coins, which Place more coins adds. Esc stops playing.",
            sign: Sign::Playing,
            place: None,
        },
    ],
};

pub const PLACE_COINS: GuideDef = GuideDef {
    id: "place_coins",
    title: "Place more coins",
    result: "Five coins around the world, each with the first coin's rules, sound and physics.",
    group: Group::Game,
    practice: Some(&practice::COIN_GAME),
    steps: &[
        Step {
            name: "Pick the coin",
            how: "Press Model in the row of modes, then Look around in the Tool shelf (key 1). Click Coin in the In the scene list on the left.",
            sign: Sign::When("the coin is picked in Model mode", |a| {
                a.mode == Mode::Model
                    && a.models
                        .doc
                        .active_model()
                        .is_some_and(|m| m.name == "Coin")
            }),
            place: with(Mode::Model, Tool::Look),
        },
        Step {
            name: "Duplicate it",
            how: "Press Duplicate in the Inspector (Shift+D). The copy has the coin's rules, physics and colour, and Move is picked so you can place it.",
            sign: Sign::Change(Part::Models, "Duplicated"),
            place: at(Mode::Model),
        },
        Step {
            name: "Spread them out",
            how: "Drag the arrows in the 3D view to move the copy somewhere else. Duplicate and move again until there are five coins, some easy to find and some hidden.",
            sign: Sign::When("there are five coins", |a| {
                a.models
                    .doc
                    .list
                    .models
                    .iter()
                    .filter(|m| m.name.starts_with("Coin"))
                    .count()
                    >= 5
            }),
            place: with(Mode::Model, Tool::Move),
        },
        Step {
            name: "Check all five count",
            how: "Press Play in the top bar (F5), then Play on the menu, and walk through each coin. Each one plays its sound and goes, and the score goes up by 1. At five, You win shows.",
            sign: Sign::Playing,
            place: None,
        },
    ],
};

pub const RULE_IN_CSHARP: GuideDef = GuideDef {
    id: "rule_in_csharp",
    title: "Write a rule in C#",
    result: "A C# script that runs in Play mode beside the Logic graphs. It needs the .NET 10 SDK on this computer.",
    group: Group::Game,
    practice: Some(&practice::HILLS),
    steps: &[
        Step {
            name: "Go to Logic",
            how: "Press Logic in the row of modes. In Logic list on the left, pick what the rules belong to under Game rules on, such as The whole scene.",
            sign: Sign::Mode(Mode::Logic),
            place: at(Mode::Logic),
        },
        Step {
            name: "Add a script",
            how: "In Logic list, press Add a C# script. It starts as a small script that works, so you can change it a bit at a time. You can undo this.",
            sign: Sign::Change(Part::Logic, "Added Script"),
            place: at(Mode::Logic),
        },
        Step {
            name: "Change it",
            how: "In the middle, change the words inside ShowText(...) to your own. Show as C# on a Logic graph shows the same rules written in C#.",
            sign: Sign::Change(Part::Logic, "Edited"),
            place: at(Mode::Logic),
        },
        Step {
            name: "Check it",
            how: "Press Check the script. The bottom bar says if there is a mistake and on which line. Then press Next step.",
            sign: Sign::You,
            place: at(Mode::Logic),
        },
        Step {
            name: "Play it",
            how: "Press Play in the top bar (F5). Your words show in the strip above the view. docs/CSHARP.md says how to get .NET if Play asks for it.",
            sign: Sign::Playing,
            place: None,
        },
    ],
};

pub const GAME_UI: GuideDef = GuideDef {
    id: "game_ui",
    title: "Menu 1: a main menu and a score",
    result: "A main menu with your game's name, and a HUD that shows Coins: and the score.",
    group: Group::Game,
    practice: Some(&practice::COIN_COUNTED),
    steps: &[
        Step {
            name: "Open Menus and HUD",
            how: "Press Menus and HUD in the row of modes at the top. Screens the player sees, like menus and the score, are made here.",
            sign: Sign::When("Menus and HUD is open", |a| a.mode == Mode::GameUi),
            place: at(Mode::GameUi),
        },
        Step {
            name: "Add a main menu",
            how: "Under Screens on the left, press Add a ready-made screen, then Main menu.",
            sign: Sign::When("there is a Main menu screen", |a| {
                screen_named(a, "Main menu")
            }),
            place: at(Mode::GameUi),
        },
        Step {
            name: "Add a HUD",
            how: "Press Add a ready-made screen again, then HUD. The HUD comes with a score at the top left.",
            sign: Sign::When("there is a HUD screen", |a| screen_named(a, "HUD")),
            place: at(Mode::GameUi),
        },
        Step {
            name: "Pick the main menu's title",
            how: "Under Screens on the left, press Main menu. Then under On this screen, press Text: Title, the big words at the top.",
            sign: Sign::When("the main menu's title is picked", |a| {
                picked_text_on(a, "Main menu", "Title")
            }),
            place: at(Mode::GameUi),
        },
        Step {
            name: "Name your game",
            how: "In the Inspector on the right, under What it says (open it if it's closed), change My game to Coin hunt, or your game's own name.",
            sign: Sign::When("the main menu says your game's name", title_changed),
            place: at(Mode::GameUi),
        },
        Step {
            name: "Pick the score",
            how: "Under Screens on the left, press HUD. Then under On this screen, press Text: Score, the score at the top left.",
            sign: Sign::When("the HUD's score is picked", |a| {
                picked_text_on(a, "HUD", "Score")
            }),
            place: at(Mode::GameUi),
        },
        Step {
            name: "Show Coins: and the score",
            how: "In the Inspector, under What it says (open it if it's closed), change the words to Coins: {Score}. {Score} shows the variable Score while playing.",
            sign: Sign::When("the HUD shows the score in your words", |a| {
                hud_score_changed(a)
            }),
            place: at(Mode::GameUi),
        },
    ],
};

pub const GAME_UI_START: GuideDef = GuideDef {
    id: "game_ui_start",
    title: "Menu 2: start the score at 0, then play",
    result: "Scene rules that set Score to 0 when the player presses Play on the main menu, and a game that starts from the menu.",
    group: Group::Game,
    practice: Some(&practice::MENU_MADE),
    steps: &[
        Step {
            name: "Look at it on a phone",
            how: "Above the canvas, click the list that says Look at it on and pick Phone on its side. Everything stays in its corner. Then press Next step.",
            sign: Sign::You,
            place: at(Mode::GameUi),
        },
        Step {
            name: "Open the scene's rules",
            how: "Press Logic in the row of modes, then Logic list on the left. Pick The whole scene (1) in the Game rules on list: the rules that count coins.",
            sign: Sign::When("the whole scene's rules are open in Logic mode", |a| {
                scene_rules_shown(a)
            }),
            place: None,
        },
        Step {
            name: "Add When a button is pressed",
            how: "Press Boxes on the left. Type button is pressed in Search boxes, then press When a button is pressed.",
            sign: Sign::When("there is a When a button is pressed box", |a| {
                has_box(a, "When a button is pressed")
            }),
            place: at(Mode::Logic),
        },
        Step {
            name: "Pick the Play button",
            how: "Click the title of the When a button is pressed box. In the Inspector on the right, pick Play (on Main menu) in the Button list.",
            sign: Sign::When("When a button is pressed listens to Play", |a| {
                named(a, "When a button is pressed", "Play")
            }),
            place: at(Mode::Logic),
        },
        Step {
            name: "Add a Set variable box",
            how: "Type set variable in Search boxes, then press Set variable. It sets Score.",
            sign: Sign::When("there is a Set variable box", |a| {
                has_box(a, "Set variable")
            }),
            place: at(Mode::Logic),
        },
        Step {
            name: "Link Then to Go",
            how: "Press Tidy up above the canvas. Drag from Then on When a button is pressed to Go on Set variable.",
            sign: Sign::When("When a button is pressed is linked to Set variable", |a| {
                linked(a, "When a button is pressed", "Set variable", "")
            }),
            place: at(Mode::Logic),
        },
        Step {
            name: "Set it to 0",
            how: "Click the title of the Set variable box. In the Inspector, type 0 in To.",
            sign: Sign::When("Set variable sets 0", |a| typed(a, "Set variable", 1, 0.0)),
            place: at(Mode::Logic),
        },
        Step {
            name: "Play it from the menu",
            how: "Press Play in the top bar (F5). The main menu shows: press Play on it. Coins: 0 shows at the top left. Quit stops playing.",
            sign: Sign::Playing,
            place: None,
        },
    ],
};

/// A text on a screen shows {Score} and isn't the ready-made HUD's words.
/// Whether the text named `element` on this screen is picked in Menus and
/// HUD.
fn picked_text_on(a: &EditorApp, screen: &str, element: &str) -> bool {
    a.mode == Mode::GameUi
        && a.game_ui
            .doc
            .screens
            .get(a.game_ui.screen)
            .is_some_and(|s| s.name == screen)
        && a.game_ui
            .picked_element()
            .is_some_and(|e| e.name == element)
}

/// Whether the main menu's title says something other than My game.
fn title_changed(a: &EditorApp) -> bool {
    a.game_ui.doc.screens.iter().any(|s| {
        s.name == "Main menu"
            && tf_ui::model::walk(&s.elements).iter().any(|e| {
                e.name == "Title"
                    && e.kind
                        .text()
                        .is_some_and(|(t, _)| !t.trim().is_empty() && t.trim() != "My game")
            })
    })
}

/// Whether a screen has this name.
fn screen_named(a: &EditorApp, name: &str) -> bool {
    a.game_ui.doc.screens.iter().any(|s| s.name == name)
}

/// Whether the screen with this name has words that say this.
fn screen_says(a: &EditorApp, screen: &str, words: &str) -> bool {
    a.game_ui.doc.screens.iter().any(|s| {
        s.name == screen
            && tf_ui::model::walk(&s.elements)
                .iter()
                .any(|e| e.kind.text().is_some_and(|(t, _)| t.trim() == words))
    })
}

/// Whether the whole scene's rules are open in Logic mode.
fn scene_rules_shown(a: &EditorApp) -> bool {
    a.mode == Mode::Logic
        && a.logic.owner.as_deref() == Some(tf_logic::SCENE)
        && a.logic.current().is_some()
}

/// How many boxes in the open rules have this title.
fn boxes_titled(a: &EditorApp, title: &str) -> usize {
    a.logic.current().map_or(0, |b| {
        b.graph
            .nodes()
            .iter()
            .filter(|n| n.kind.op.word().title == title)
            .count()
    })
}

fn hud_score_changed(a: &crate::app::EditorApp) -> bool {
    a.game_ui.doc.screens.iter().any(|s| {
        tf_ui::model::walk(&s.elements).iter().any(|e| {
            e.kind
                .text()
                .is_some_and(|(t, _)| t.contains("{Score}") && t != "Score: {Score}")
        })
    })
}

// ---- Phone mini games -------------------------------------------------------------
//
// Four small games made from an empty scene with only Logic boxes and the
// Phones shelf: no ready-made player. A pretend phone stands in for a real
// one while making them, and in the run-throughs.

/// The scene's model with this name.
fn model<'a>(a: &'a EditorApp, name: &str) -> Option<&'a tf_model::Model> {
    a.models.doc.list.models.iter().find(|m| m.name == name)
}

/// The physics settings of the model with this name.
fn physics_of(a: &EditorApp, name: &str) -> Option<tf_physics::Settings> {
    model(a, name).map(|m| a.physics.get(&crate::physics_ui::model_key(m.id), None))
}

/// The model with this name is resized: wider, flatter or longer than the
/// cube or ball it started as.
fn resized(a: &EditorApp, name: &str) -> bool {
    model(a, name).is_some_and(|m| m.transform.scale != tf_core::glam::Vec3::ONE)
}

/// The open rules have a box titled `title` whose input `pin` holds `v`.
fn typed(a: &EditorApp, title: &str, pin: usize, v: f32) -> bool {
    a.logic.current().is_some_and(|b| {
        b.graph.nodes().iter().any(|n| {
            n.kind.op.word().title == title
                && matches!(
                    n.kind.values.get(pin),
                    Some(Some(tf_logic::Value::Number(x))) if (x - v).abs() < 0.01
                )
        })
    })
}

/// The open rules are on the model with this name.
fn rules_on(a: &EditorApp, name: &str) -> bool {
    model(a, name).is_some_and(|m| {
        a.logic.owner.as_deref() == Some(crate::physics_ui::model_key(m.id).as_str())
            && a.logic.current().is_some()
    })
}

pub const PHONE_READY: GuideDef = GuideDef {
    id: "phone_ready",
    title: "Get a scene ready for phone games",
    result: "Flat ground, the free camera, no ready-made player, and a pretend phone to try games with.",
    group: Group::Game,
    practice: None,
    steps: &[
        Step {
            name: "Start an empty scene",
            how: "Press File in the top bar, then New scene. Anything you hadn't saved goes to the autosave first.",
            sign: Sign::Said("Started a new scene"),
            place: None,
        },
        Step {
            name: "Open the ground tools",
            how: "Press Terrain in the row of modes at the top, then Look around in the Tool shelf on the left (key 1).",
            sign: Sign::When("Look around is picked in Terrain mode", |a| {
                a.mode == Mode::Terrain && a.tool == Tool::Look
            }),
            place: None,
        },
        Step {
            name: "Make the ground flat",
            how: "In the Inspector on the right, press New flat terrain. Then press Apply at the top of the 3D view.",
            sign: Sign::Change(Part::Ground, "Made a new flat"),
            place: with(Mode::Terrain, Tool::Look),
        },
        Step {
            name: "Pick Free camera",
            how: "Next to Play in the top bar, click the list and pick Free camera. When you press Play, the camera starts where your view is and stays there unless you press W A S D.",
            sign: Sign::When("Free camera is picked", |a| {
                a.play.player.kind == tf_play::PlayerKind::FreeCamera
            }),
            place: None,
        },
        Step {
            name: "Clear out the ready-made player",
            how: "Press Logic in the row of modes. In Logic list on the left, pick The player under Game rules on. Press Delete under the list, then Delete again, until no behaviours are left.",
            sign: Sign::When("The player has no rules left", |a| {
                a.logic
                    .behaviours
                    .get(tf_logic::PLAYER)
                    .is_none_or(|l| l.is_empty())
            }),
            place: at(Mode::Logic),
        },
        Step {
            name: "Add a pretend phone",
            how: "Press Window in the top bar, then Phones: a Phones tab opens beside the Inspector. Press Add a pretend phone; its sliders lean and turn it. Then press the Inspector tab, left of Phones, to go back.",
            sign: Sign::When("a pretend phone is in and the Inspector shows", |a| {
                a.layout_state.right_tab == crate::layout::RightTab::Inspector
                    && a.play
                        .phones
                        .hub
                        .lock()
                        .is_ok_and(|p| (0..tf_motion::SEATS).any(|s| p.is_pretend(s)))
            }),
            place: None,
        },
    ],
};

/// The open rules have a box titled `title`.
fn has_box(a: &EditorApp, title: &str) -> bool {
    a.logic.current().is_some_and(|b| {
        b.graph
            .nodes()
            .iter()
            .any(|n| n.kind.op.word().title == title)
    })
}

/// The open rules have a box titled `title` with this text typed in it.
fn said(a: &EditorApp, title: &str, text: &str) -> bool {
    a.logic.current().is_some_and(|b| {
        b.graph.nodes().iter().any(|n| {
            n.kind.op.word().title == title
                && n.kind
                    .values
                    .iter()
                    .any(|v| matches!(v, Some(tf_logic::Value::Text(t)) if t == text))
        })
    })
}

/// The two models with these names stand at least `m` metres apart.
fn apart(a: &EditorApp, one: &str, other: &str, m: f32) -> bool {
    match (model(a, one), model(a, other)) {
        (Some(x), Some(y)) => x.transform.translation.distance(y.transform.translation) >= m,
        _ => false,
    }
}

// Each Tilt step is done in one window with at most three things, so its
// picture can ring every one of them, dots included.

pub const PHONE_MARBLE: GuideDef = GuideDef {
    id: "phone_marble",
    title: "Tilt 1: roll a marble by leaning",
    result: "A marble that rolls the way the phone leans.",
    group: Group::Game,
    practice: Some(&practice::PHONE_READY),
    steps: &[
        Step {
            name: "Add the marble",
            how: "In the Inspector on the right, under Add a shape, pick Ball (rings) in the list and press Add. Then type Marble in Name, at the top of the Inspector.",
            sign: Sign::When("there is a model called Marble", |a| {
                model(a, "Marble").is_some()
            }),
            place: with(Mode::Model, Tool::Look),
        },
        Step {
            name: "Let it roll",
            how: "Lower down in the Inspector, open Physics and press Pushed by physics.",
            sign: Sign::When("the Marble is pushed by physics", |a| {
                physics_of(a, "Marble")
                    .is_some_and(|s| s.moves == tf_physics::Moves::PushedByPhysics)
            }),
            place: with(Mode::Model, Tool::Look),
        },
        Step {
            name: "Give the marble rules",
            how: "Press Logic list at the top left. Pick Model: Marble in the Game rules on list under it, then press Add a behaviour.",
            sign: Sign::When("the Marble has rules open", |a| rules_on(a, "Marble")),
            place: at(Mode::Logic),
        },
        Step {
            name: "Add an Every step box",
            how: "Press Boxes, next to Logic list. Under When, click Every step. Its box appears on the canvas in the middle.",
            sign: Sign::When("the rules have an Every step box", |a| {
                has_box(a, "Every step")
            }),
            place: at(Mode::Logic),
        },
        Step {
            name: "Add an Add force box",
            how: "Click Search boxes, under Add a box, and type add force. Then click Add force in the list under it.",
            sign: Sign::When("the rules have an Add force box", |a| {
                has_box(a, "Add force")
            }),
            place: at(Mode::Logic),
        },
        Step {
            name: "Add a Phone tilt box",
            how: "Type phone tilt in Search boxes, in place of add force. Then click Phone tilt in the list under it.",
            sign: Sign::When("the rules have a Phone tilt box", |a| {
                has_box(a, "Phone tilt")
            }),
            place: at(Mode::Logic),
        },
        Step {
            name: "Link the boxes",
            how: "On the canvas, drag from Then, the dot right of Every step, to Go, the top dot left of Add force. Then drag from Move, right of Phone tilt, to Force, left of Add force.",
            sign: Sign::When("Every step and Phone tilt are linked to Add force", |a| {
                linked(a, "Every step", "Add force", "") && linked(a, "Phone tilt", "Add force", "")
            }),
            place: at(Mode::Logic),
        },
        Step {
            name: "Push at once",
            how: "Click the title of the Add force box on the canvas. In the Inspector on the right, pick VelocityChange in the Mode list.",
            sign: Sign::When("Add force pushes with VelocityChange", |a| {
                linked(a, "Phone tilt", "Add force", "VelocityChange")
            }),
            place: at(Mode::Logic),
        },
    ],
};

pub const PHONE_MARBLE_GOAL: GuideDef = GuideDef {
    id: "phone_marble_goal",
    title: "Tilt 2: a goal that says You win",
    result: "A goal the marble rolls into, and words that say You win when it does.",
    group: Group::Game,
    practice: Some(&practice::PHONE_MARBLE_ROLLS),
    steps: &[
        Step {
            name: "Add the goal",
            how: "In the Inspector on the right, under Add a shape, pick Cylinder in the list and press Add. Then type Goal in Name, at the top of the Inspector.",
            sign: Sign::When("there is a model called Goal", |a| {
                model(a, "Goal").is_some()
            }),
            place: with(Mode::Model, Tool::Look),
        },
        Step {
            name: "Make it wide",
            how: "In the Inspector, open Place, turn and size. Type 2 in the x box after Size, and 2 in the z box, so the goal is easy to roll into.",
            sign: Sign::When("the Goal is resized", |a| resized(a, "Goal")),
            place: with(Mode::Model, Tool::Look),
        },
        Step {
            name: "Move the goal away",
            how: "Press Move in the Tool shelf on the left (key W). In the 3D view, drag the goal's red arrow until it stands about 5 metres from the marble.",
            sign: Sign::When("the Goal is 3 metres or more from the Marble", |a| {
                apart(a, "Goal", "Marble", 3.0)
            }),
            place: with(Mode::Model, Tool::Move),
        },
        Step {
            name: "Let the marble roll in",
            how: "In the Inspector, open Physics and tick Trigger zone. Things roll into a trigger zone instead of bumping into it.",
            sign: Sign::When("the Goal is a trigger zone", |a| {
                physics_of(a, "Goal").is_some_and(|s| s.trigger_zone)
            }),
            place: with(Mode::Model, Tool::Move),
        },
        Step {
            name: "Give the goal rules",
            how: "Press Logic list at the top left. Pick Model: Goal in the Game rules on list under it, then press Add a behaviour.",
            sign: Sign::When("the Goal has rules open", |a| rules_on(a, "Goal")),
            place: at(Mode::Logic),
        },
        Step {
            name: "Add the two boxes",
            how: "Press Boxes and click When something enters, under When. Then type show text in Search boxes and click Show text.",
            sign: Sign::When("the rules have When something enters and Show text", |a| {
                has_box(a, "When something enters") && has_box(a, "Show text")
            }),
            place: at(Mode::Logic),
        },
        Step {
            name: "Link them",
            how: "On the canvas, drag from Then, the top dot right of When something enters, to Go, the top dot left of Show text.",
            sign: Sign::When("When something enters is linked to Show text", |a| {
                linked(a, "When something enters", "Show text", "")
            }),
            place: at(Mode::Logic),
        },
        Step {
            name: "Say You win",
            how: "Click the title of the Show text box on the canvas. In the Inspector on the right, type You win! in Text.",
            sign: Sign::When("Show text says You win!", |a| {
                said(a, "Show text", "You win!")
            }),
            place: at(Mode::Logic),
        },
    ],
};

pub const PHONE_MARBLE_WALL: GuideDef = GuideDef {
    id: "phone_marble_wall",
    title: "Tilt 3: a wall, a buzz, then play",
    result: "A wall to steer round, a buzz you feel on a real phone when you win, and the whole game played.",
    group: Group::Game,
    practice: Some(&practice::PHONE_MARBLE_GOAL),
    steps: &[
        Step {
            name: "Roll into the goal",
            how: "Press Play at the top. Press Phones, next to Stop, and drag Lean right: the marble rolls into the goal and You win! shows. Press Stop, then Next step.",
            sign: Sign::You,
            place: None,
        },
        Step {
            name: "Add the wall",
            how: "In the Inspector on the right, under Add a shape, pick Cube in the list and press Add. Then type Wall in Name, at the top of the Inspector.",
            sign: Sign::When("there is a model called Wall", |a| {
                model(a, "Wall").is_some()
            }),
            place: with(Mode::Model, Tool::Look),
        },
        Step {
            name: "Make it long and thin",
            how: "In the Inspector, open Place, turn and size. Type 4 in the x box after Size, and 0.3 in the z box.",
            sign: Sign::When("the Wall is resized", |a| resized(a, "Wall")),
            place: with(Mode::Model, Tool::Look),
        },
        Step {
            name: "Put it in the way",
            how: "Press Move in the Tool shelf on the left (key W). In the 3D view, drag the wall's arrows until it stands between the marble and the goal.",
            sign: Sign::When("the Wall has moved off the Marble", |a| {
                apart(a, "Wall", "Marble", 1.0)
            }),
            place: with(Mode::Model, Tool::Move),
        },
        Step {
            name: "Open the goal's rules",
            how: "Press Logic list at the top left. Pick Model: Goal (1) in the Game rules on list under it: (1) is its one behaviour. Its rules open on the canvas.",
            sign: Sign::When("the Goal's rules are open in Logic mode", |a| {
                a.mode == Mode::Logic && rules_on(a, "Goal")
            }),
            place: at(Mode::Logic),
        },
        Step {
            name: "Add a Buzz phone box",
            how: "Press Boxes, next to Logic list. Type buzz phone in Search boxes and click Buzz phone in the list under it.",
            sign: Sign::When("the rules have a Buzz phone box", |a| {
                has_box(a, "Buzz phone")
            }),
            place: at(Mode::Logic),
        },
        Step {
            name: "Buzz after the words",
            how: "On the canvas, drag from Then, the dot right of Show text, to Go, the top dot left of Buzz phone.",
            sign: Sign::When("Show text is linked to Buzz phone", |a| {
                linked(a, "Show text", "Buzz phone", "")
            }),
            place: at(Mode::Logic),
        },
        Step {
            name: "Play it",
            how: "Press Play at the top, then Phones next to Stop. Drag Lean right and Tip away to roll the marble round the wall into the goal.",
            sign: Sign::Playing,
            place: None,
        },
    ],
};

/// The model with this name stands at least `m` metres from every other model.
fn clear_of_others(a: &EditorApp, name: &str, m: f32) -> bool {
    model(a, name).is_some_and(|me| {
        a.models.doc.list.models.iter().all(|o| {
            o.id == me.id || o.transform.translation.distance(me.transform.translation) >= m
        })
    })
}

/// Every box of the open rules shows whole on the canvas, as Tidy up
/// leaves them.
fn all_boxes_show(a: &EditorApp) -> bool {
    let view = &a.logic.view;
    let canvas = view.canvas_rect();
    a.logic.current().is_some_and(|b| {
        b.graph.nodes().iter().all(|n| {
            let size = crate::graph_view::node_size(&n.kind);
            let r = eframe::egui::Rect::from_min_size(
                canvas.min + view.pan() + eframe::egui::vec2(n.pos[0], n.pos[1]) * view.zoom(),
                eframe::egui::vec2(size[0], size[1]) * view.zoom(),
            );
            canvas.contains_rect(r)
        })
    })
}

/// Ask the pretend phones something.
fn pretend(a: &EditorApp, ask: impl FnOnce(&tf_motion::Phones) -> bool) -> bool {
    a.play.phones.hub.lock().is_ok_and(|p| ask(&p))
}

/// The open rules are this model's, shown in Logic mode.
fn rules_shown(a: &EditorApp, name: &str) -> bool {
    a.mode == Mode::Logic && rules_on(a, name)
}

pub const PHONE_SAFE: GuideDef = GuideDef {
    id: "phone_safe",
    title: "Twist 1: a needle that turns",
    result: "A long thin needle with rules that set which way it points, every step.",
    group: Group::Game,
    practice: Some(&practice::PHONE_READY),
    steps: &[
        Step {
            name: "Add the needle",
            how: "In the Inspector on the right, under Add a shape, pick Cube in the list and press Add. Then type Needle in Name, at the top of the Inspector.",
            sign: Sign::When("there is a model called Needle", |a| {
                model(a, "Needle").is_some()
            }),
            place: with(Mode::Model, Tool::Look),
        },
        Step {
            name: "Make it long and thin",
            how: "In the Inspector, open Place, turn and size. Type 3 in the x box after Size, and 0.2 in the y box.",
            sign: Sign::When("the Needle is resized", |a| resized(a, "Needle")),
            place: with(Mode::Model, Tool::Look),
        },
        Step {
            name: "Give it room",
            how: "If the needle sits on another game's things, press Move in the Tool shelf on the left (key W). In the 3D view, drag its blue arrow about 20 metres away.",
            sign: Sign::When("the Needle is 3 metres or more from everything else", |a| {
                clear_of_others(a, "Needle", 3.0)
            }),
            place: with(Mode::Model, Tool::Move),
        },
        Step {
            name: "Give the needle rules",
            how: "Press Logic list at the top left. Pick Model: Needle in the Game rules on list under it, then press Add a behaviour.",
            sign: Sign::When("the Needle has rules open", |a| rules_on(a, "Needle")),
            place: at(Mode::Logic),
        },
        Step {
            name: "Add an Every step box",
            how: "Press Boxes, next to Logic list. Under When, click Every step. Its box appears on the canvas in the middle.",
            sign: Sign::When("the rules have an Every step box", |a| {
                has_box(a, "Every step")
            }),
            place: at(Mode::Logic),
        },
        Step {
            name: "Add a Set rotation box",
            how: "Click Search boxes, under Add a box, and type set rotation. Then click Set rotation in the list under it.",
            sign: Sign::When("the rules have a Set rotation box", |a| {
                has_box(a, "Set rotation")
            }),
            place: at(Mode::Logic),
        },
        Step {
            name: "Add a Rotation from angles box",
            how: "Type rotation from angles in Search boxes, in place of set rotation. Then click Rotation from angles in the list under it.",
            sign: Sign::When("the rules have a Rotation from angles box", |a| {
                has_box(a, "Rotation from angles")
            }),
            place: at(Mode::Logic),
        },
        Step {
            name: "Link the boxes",
            how: "On the canvas, drag from Then, the dot right of Every step, to Go, the top dot left of Set rotation. Then drag from Rotation, right of Rotation from angles, to To, left of Set rotation.",
            sign: Sign::When(
                "Every step and Rotation from angles are linked to Set rotation",
                |a| {
                    linked(a, "Every step", "Set rotation", "")
                        && linked(a, "Rotation from angles", "Set rotation", "")
                },
            ),
            place: at(Mode::Logic),
        },
    ],
};

pub const PHONE_SAFE_TWIST: GuideDef = GuideDef {
    id: "phone_safe_twist",
    title: "Twist 2: turn the needle by twisting",
    result: "The needle turns as you twist the phone like a key.",
    group: Group::Game,
    practice: Some(&practice::NEEDLE_TURNS),
    steps: &[
        Step {
            name: "Open the needle's rules",
            how: "Press Logic list at the top left. Pick Model: Needle (1) in the Game rules on list under it: (1) is its one behaviour. Its rules open on the canvas.",
            sign: Sign::When("the Needle's rules are open in Logic mode", |a| {
                rules_shown(a, "Needle")
            }),
            place: at(Mode::Logic),
        },
        Step {
            name: "Add a Phone twist box",
            how: "Press Boxes, next to Logic list. Type phone twist in Search boxes and click Phone twist in the list under it.",
            sign: Sign::When("the rules have a Phone twist box", |a| {
                has_box(a, "Phone twist")
            }),
            place: at(Mode::Logic),
        },
        Step {
            name: "Add a Times box",
            how: "Type times in Search boxes, in place of phone twist. Then click Times in the list under it.",
            sign: Sign::When("the rules have a Times box", |a| has_box(a, "Times")),
            place: at(Mode::Logic),
        },
        Step {
            name: "Link the twist to the angle",
            how: "On the canvas, drag from Twist, the dot right of Phone twist, to A, the top dot left of Times. Then drag from Result, right of Times, to Y, left of Rotation from angles.",
            sign: Sign::When(
                "Phone twist goes through Times into Rotation from angles",
                |a| {
                    linked(a, "Phone twist", "Times", "")
                        && linked(a, "Times", "Rotation from angles", "")
                },
            ),
            place: at(Mode::Logic),
        },
        Step {
            name: "Turn a quarter for a full twist",
            how: "Click the title of the Times box on the canvas. In the Inspector on the right, type -90 in B.",
            sign: Sign::When("Times has -90 in B", |a| typed(a, "Times", 1, -90.0)),
            place: at(Mode::Logic),
        },
        Step {
            name: "Try the twist",
            how: "Press Play at the top. Press Phones, next to Stop, and drag Lean right: held upright, that twists the phone like a key, and the needle turns.",
            sign: Sign::Playing,
            place: None,
        },
    ],
};

pub const PHONE_SAFE_DOOR: GuideDef = GuideDef {
    id: "phone_safe_door",
    title: "Twist 3: a door with four boxes",
    result: "A door beside the needle, with the four boxes that will open it on A.",
    group: Group::Game,
    practice: Some(&practice::NEEDLE_TWISTS),
    steps: &[
        Step {
            name: "Add the door",
            how: "Press Stop at the top if the game is playing. In the Inspector, under Add a shape, pick Cube in the list and press Add. Then type Door in Name.",
            sign: Sign::When("there is a model called Door", |a| {
                model(a, "Door").is_some()
            }),
            place: with(Mode::Model, Tool::Look),
        },
        Step {
            name: "Make it door shaped",
            how: "In the Inspector, open Place, turn and size. Type 2 in the x box after Size, and 3 in the y box.",
            sign: Sign::When("the Door is resized", |a| resized(a, "Door")),
            place: with(Mode::Model, Tool::Look),
        },
        Step {
            name: "Put it beside the needle",
            how: "Press Move in the Tool shelf on the left (key W). In the 3D view, drag the door's red arrow until it stands about 3 metres from the needle.",
            sign: Sign::When("the Door stands 2 to 6 metres from the Needle", |a| {
                apart(a, "Door", "Needle", 2.0) && !apart(a, "Door", "Needle", 6.0)
            }),
            place: with(Mode::Model, Tool::Move),
        },
        Step {
            name: "Give the door rules",
            how: "Press Logic list at the top left. Pick Model: Door in the Game rules on list under it, then press Add a behaviour.",
            sign: Sign::When("the Door has rules open", |a| rules_on(a, "Door")),
            place: at(Mode::Logic),
        },
        Step {
            name: "Wait for the A button",
            how: "Press Boxes, next to Logic list. Type phone button in Search boxes and click When a phone button is pressed.",
            sign: Sign::When("the rules have When a phone button is pressed", |a| {
                has_box(a, "When a phone button is pressed")
            }),
            place: at(Mode::Logic),
        },
        Step {
            name: "Add an If box",
            how: "Type if in Search boxes, in place of phone button. Then click If in the list under it.",
            sign: Sign::When("the rules have an If box", |a| has_box(a, "If")),
            place: at(Mode::Logic),
        },
        Step {
            name: "Add a Hide box",
            how: "Type hide in Search boxes, in place of if. Then click Hide in the list under it.",
            sign: Sign::When("the rules have a Hide box", |a| has_box(a, "Hide")),
            place: at(Mode::Logic),
        },
        Step {
            name: "Add a Buzz phone box",
            how: "Type buzz phone in Search boxes, in place of hide. Then click Buzz phone in the list under it.",
            sign: Sign::When("the rules have a Buzz phone box", |a| {
                has_box(a, "Buzz phone")
            }),
            place: at(Mode::Logic),
        },
    ],
};

pub const PHONE_SAFE_OPEN: GuideDef = GuideDef {
    id: "phone_safe_open",
    title: "Twist 4: link the door and the twist",
    result: "The door's boxes linked, and boxes that say how far the twist is from the secret spot.",
    group: Group::Game,
    practice: Some(&practice::SAFE_DOOR_BOXES),
    steps: &[
        Step {
            name: "Open the door's rules",
            how: "Press Logic list at the top left. Pick Model: Door (1) in the Game rules on list under it. Then press Tidy up, above the canvas, to set its boxes out in columns.",
            sign: Sign::When("the Door's rules are open, every box showing", |a| {
                rules_shown(a, "Door") && all_boxes_show(a)
            }),
            place: at(Mode::Logic),
        },
        Step {
            name: "Open on yes, buzz on no",
            how: "On the canvas, drag from Then, right of When a phone button is pressed, to Go, left of If. Drag from Yes, right of If, to Go on Hide, and from No to Go on Buzz phone.",
            sign: Sign::When("If is linked to Hide and Buzz phone", |a| {
                linked(a, "When a phone button is pressed", "If", "")
                    && linked(a, "If", "Hide", "")
                    && linked(a, "If", "Buzz phone", "")
            }),
            place: at(Mode::Logic),
        },
        Step {
            name: "Add a Phone twist box",
            how: "Press Boxes, next to Logic list. Type phone twist in Search boxes and click Phone twist in the list under it.",
            sign: Sign::When("the rules have a Phone twist box", |a| {
                has_box(a, "Phone twist")
            }),
            place: at(Mode::Logic),
        },
        Step {
            name: "Add a Take away box",
            how: "Type take away in Search boxes, in place of phone twist. Then click Take away in the list under it.",
            sign: Sign::When("the rules have a Take away box", |a| {
                has_box(a, "Take away")
            }),
            place: at(Mode::Logic),
        },
        Step {
            name: "Add an Abs box",
            how: "Type abs in Search boxes, in place of take away. Then click Abs in the list under it.",
            sign: Sign::When("the rules have an Abs box", |a| has_box(a, "Abs")),
            place: at(Mode::Logic),
        },
        Step {
            name: "Add an Is less than box",
            how: "Type is less than in Search boxes, in place of abs. Then click Is less than in the list under it.",
            sign: Sign::When("the rules have an Is less than box", |a| {
                has_box(a, "Is less than")
            }),
            place: at(Mode::Logic),
        },
        Step {
            name: "Link the twist through",
            how: "On the canvas, drag from Twist, right of Phone twist, to A, left of Take away. Then drag from Left, right of Take away, to A, left of Abs.",
            sign: Sign::When("Phone twist goes through Take away into Abs", |a| {
                linked(a, "Phone twist", "Take away", "") && linked(a, "Take away", "Abs", "")
            }),
            place: at(Mode::Logic),
        },
        Step {
            name: "Let it decide",
            how: "Press Tidy up, above the canvas, so every box shows in columns. Drag from Result, right of Abs, to A, left of Is less than. Then from Result, right of Is less than, to Is it so, left of If.",
            sign: Sign::When("Is less than decides on If", |a| {
                linked(a, "Abs", "Is less than", "") && linked(a, "Is less than", "If", "")
            }),
            place: at(Mode::Logic),
        },
    ],
};

pub const PHONE_SAFE_SPOT: GuideDef = GuideDef {
    id: "phone_safe_spot",
    title: "Twist 5: set the secret spot, then play",
    result: "A safe that opens when you press A with the needle at the secret spot.",
    group: Group::Game,
    practice: Some(&practice::SAFE_LINKED),
    steps: &[
        Step {
            name: "Open the door's rules",
            how: "Press Logic list at the top left. Pick Model: Door (1) in the Game rules on list under it: (1) is its one behaviour. Its rules open on the canvas.",
            sign: Sign::When("the Door's rules are open in Logic mode", |a| {
                rules_shown(a, "Door")
            }),
            place: at(Mode::Logic),
        },
        Step {
            name: "Set the secret spot",
            how: "Click the title of the Take away box on the canvas. In the Inspector on the right, type 0.5 in B.",
            sign: Sign::When("Take away has 0.5 in B", |a| typed(a, "Take away", 1, 0.5)),
            place: at(Mode::Logic),
        },
        Step {
            name: "Say how close is close",
            how: "Click the title of the Is less than box on the canvas. In the Inspector on the right, type 0.15 in B.",
            sign: Sign::When("Is less than has 0.15 in B", |a| {
                typed(a, "Is less than", 1, 0.15)
            }),
            place: at(Mode::Logic),
        },
        Step {
            name: "Twist to the spot",
            how: "Press Play at the top. Press Phones, next to Stop, and drag Lean right until the needle points a little right of straight.",
            sign: Sign::When("the game is playing with the phone twisted", |a| {
                a.playing()
                    && pretend(a, |p| {
                        p.pretend_pose(0).is_some_and(|q| q.lean_right.abs() > 5.0)
                    })
            }),
            place: None,
        },
        Step {
            name: "Press A",
            how: "In the Phones tab on the right, press Hold A. At the secret spot the door opens. Anywhere else the phone buzzes: twist a little and try again.",
            sign: Sign::When("A is held while playing", |a| {
                a.playing() && pretend(a, |p| p.last_step().readings[0].held(1))
            }),
            place: None,
        },
    ],
};

pub const PHONE_BELL: GuideDef = GuideDef {
    id: "phone_bell",
    title: "Swing 1: a puck that a swing pushes",
    result: "A puck pushed by physics, with rules that push it each time you swing the phone.",
    group: Group::Game,
    practice: Some(&practice::PHONE_READY),
    steps: &[
        Step {
            name: "Add the puck",
            how: "In the Inspector on the right, under Add a shape, pick Ball (rings) in the list and press Add. Then type Puck in Name, at the top of the Inspector.",
            sign: Sign::When("there is a model called Puck", |a| {
                model(a, "Puck").is_some()
            }),
            place: with(Mode::Model, Tool::Look),
        },
        Step {
            name: "Let it fly",
            how: "Lower down in the Inspector, open Physics and press Pushed by physics.",
            sign: Sign::When("the Puck is pushed by physics", |a| {
                physics_of(a, "Puck").is_some_and(|s| s.moves == tf_physics::Moves::PushedByPhysics)
            }),
            place: with(Mode::Model, Tool::Look),
        },
        Step {
            name: "Give it room",
            how: "If the puck sits on another game's things, press Move in the Tool shelf on the left (key W). In the 3D view, drag its blue arrow about 20 metres away.",
            sign: Sign::When("the Puck is 3 metres or more from everything else", |a| {
                clear_of_others(a, "Puck", 3.0)
            }),
            place: with(Mode::Model, Tool::Move),
        },
        Step {
            name: "Give the puck rules",
            how: "Press Logic list at the top left. Pick Model: Puck in the Game rules on list under it, then press Add a behaviour.",
            sign: Sign::When("the Puck has rules open", |a| rules_on(a, "Puck")),
            place: at(Mode::Logic),
        },
        Step {
            name: "Wait for a swing",
            how: "Press Boxes, next to Logic list. Type swung in Search boxes and click When a phone is swung in the list under it.",
            sign: Sign::When("the rules have When a phone is swung", |a| {
                has_box(a, "When a phone is swung")
            }),
            place: at(Mode::Logic),
        },
        Step {
            name: "Add an Add force box",
            how: "Type add force in Search boxes, in place of swung. Then click Add force in the list under it.",
            sign: Sign::When("the rules have an Add force box", |a| {
                has_box(a, "Add force")
            }),
            place: at(Mode::Logic),
        },
        Step {
            name: "Push on each swing",
            how: "On the canvas, drag from Then, the top dot right of When a phone is swung, to Go, the top dot left of Add force.",
            sign: Sign::When("When a phone is swung is linked to Add force", |a| {
                linked(a, "When a phone is swung", "Add force", "")
            }),
            place: at(Mode::Logic),
        },
        Step {
            name: "Push at once",
            how: "Click the title of the Add force box on the canvas. In the Inspector on the right, pick VelocityChange in the Mode list.",
            sign: Sign::When("Add force pushes with VelocityChange", |a| {
                linked(a, "When a phone is swung", "Add force", "VelocityChange")
            }),
            place: at(Mode::Logic),
        },
    ],
};

pub const PHONE_BELL_STRENGTH: GuideDef = GuideDef {
    id: "phone_bell_strength",
    title: "Swing 2: harder swing, higher puck",
    result: "The puck flies straight up, higher the harder you swing.",
    group: Group::Game,
    practice: Some(&practice::PUCK_SWINGS),
    steps: &[
        Step {
            name: "Open the puck's rules",
            how: "Press Logic list at the top left. Pick Model: Puck (1) in the Game rules on list under it: (1) is its one behaviour. Its rules open on the canvas.",
            sign: Sign::When("the Puck's rules are open in Logic mode", |a| {
                rules_shown(a, "Puck")
            }),
            place: at(Mode::Logic),
        },
        Step {
            name: "Add a Times box",
            how: "Press Boxes, next to Logic list. Type times in Search boxes and click Times in the list under it.",
            sign: Sign::When("the rules have a Times box", |a| has_box(a, "Times")),
            place: at(Mode::Logic),
        },
        Step {
            name: "Add a Position box",
            how: "Type position in Search boxes, in place of times. Then click Position, the first box in the list under it.",
            sign: Sign::When("the rules have a Position box", |a| has_box(a, "Position")),
            place: at(Mode::Logic),
        },
        Step {
            name: "Turn strength into speed up",
            how: "Press Tidy up, above the canvas. Drag from Strength, right of When a phone is swung, to A, left of Times. Then from Result, right of Times, to Y, left of Position.",
            sign: Sign::When("Strength goes through Times into Position", |a| {
                linked(a, "When a phone is swung", "Times", "")
                    && linked(a, "Times", "Position", "")
            }),
            place: at(Mode::Logic),
        },
        Step {
            name: "Push that way",
            how: "On the canvas, drag from Position, the dot right of the Position box, to Force, left of Add force.",
            sign: Sign::When("Position is linked to Add force", |a| {
                linked(a, "Position", "Add force", "")
            }),
            place: at(Mode::Logic),
        },
        Step {
            name: "Say how strong",
            how: "Click the title of the Times box on the canvas. In the Inspector on the right, type 20 in B.",
            sign: Sign::When("Times has 20 in B", |a| typed(a, "Times", 1, 20.0)),
            place: at(Mode::Logic),
        },
        Step {
            name: "Try a swing",
            how: "Press Play at the top. Press Phones, next to Stop, then press Swing under the sliders: the puck flies up and falls back.",
            sign: Sign::Playing,
            place: None,
        },
    ],
};

pub const PHONE_BELL_RING: GuideDef = GuideDef {
    id: "phone_bell_ring",
    title: "Swing 3: a bell that says Ding",
    result: "A bell high above the puck that says Ding when the puck flies into it.",
    group: Group::Game,
    practice: Some(&practice::PUCK_FLIES),
    steps: &[
        Step {
            name: "Add the bell",
            how: "Press Stop at the top if the game is playing. In the Inspector, under Add a shape, pick Cylinder in the list and press Add. Then type Bell in Name.",
            sign: Sign::When("there is a model called Bell", |a| {
                model(a, "Bell").is_some()
            }),
            place: with(Mode::Model, Tool::Look),
        },
        Step {
            name: "Hang it up high",
            how: "Press Move in the Tool shelf on the left (key W). In the 3D view, drag the bell's green arrow up about 6 metres, so it hangs above the puck.",
            sign: Sign::When(
                "the Bell hangs 4 metres or more above the Puck",
                |a| match (model(a, "Bell"), model(a, "Puck")) {
                    (Some(b), Some(p)) => {
                        let (b, p) = (b.transform.translation, p.transform.translation);
                        b.y - p.y >= 4.0 && (b.x - p.x).hypot(b.z - p.z) < 3.0
                    }
                    _ => false,
                },
            ),
            place: with(Mode::Model, Tool::Move),
        },
        Step {
            name: "Let the puck in",
            how: "In the Inspector, open Physics and tick Trigger zone. Things fly into a trigger zone instead of bumping into it.",
            sign: Sign::When("the Bell is a trigger zone", |a| {
                physics_of(a, "Bell").is_some_and(|s| s.trigger_zone)
            }),
            place: with(Mode::Model, Tool::Move),
        },
        Step {
            name: "Give the bell rules",
            how: "Press Logic list at the top left. Pick Model: Bell in the Game rules on list under it, then press Add a behaviour.",
            sign: Sign::When("the Bell has rules open", |a| rules_on(a, "Bell")),
            place: at(Mode::Logic),
        },
        Step {
            name: "Add the two boxes",
            how: "Press Boxes and click When something enters, under When. Then type show text in Search boxes and click Show text.",
            sign: Sign::When("the rules have When something enters and Show text", |a| {
                has_box(a, "When something enters") && has_box(a, "Show text")
            }),
            place: at(Mode::Logic),
        },
        Step {
            name: "Link them",
            how: "On the canvas, drag from Then, the top dot right of When something enters, to Go, the top dot left of Show text.",
            sign: Sign::When("When something enters is linked to Show text", |a| {
                linked(a, "When something enters", "Show text", "")
            }),
            place: at(Mode::Logic),
        },
        Step {
            name: "Say Ding",
            how: "Click the title of the Show text box on the canvas. In the Inspector on the right, type Ding! in Text.",
            sign: Sign::When("Show text says Ding!", |a| said(a, "Show text", "Ding!")),
            place: at(Mode::Logic),
        },
        Step {
            name: "Play it",
            how: "Press Play at the top. Press Phones, next to Stop, then press Swing: the puck flies up into the bell and Ding! shows. A gentler swing on a real phone sends it lower.",
            sign: Sign::Playing,
            place: None,
        },
    ],
};

/// The box titled `title` on the open rules finds or lists this name.
fn finds(a: &EditorApp, title: &str, name: &str) -> bool {
    a.logic.current().is_some_and(|b| {
        b.graph.nodes().iter().any(|n| {
            n.kind.op.word().title == title && (n.kind.name == name || n.kind.link.contains(name))
        })
    })
}

/// How many models have names starting with this.
fn how_many(a: &EditorApp, name: &str) -> usize {
    a.models
        .doc
        .list
        .models
        .iter()
        .filter(|m| m.name.starts_with(name))
        .count()
}

/// Models whose names start with `name` all stand at least `m` metres apart.
fn spread_out(a: &EditorApp, name: &str, m: f32) -> bool {
    let at: Vec<_> = a
        .models
        .doc
        .list
        .models
        .iter()
        .filter(|x| x.name.starts_with(name))
        .map(|x| x.transform.translation)
        .collect();
    at.iter()
        .enumerate()
        .all(|(i, p)| at[i + 1..].iter().all(|q| p.distance(*q) >= m))
}

pub const PHONE_AIM: GuideDef = GuideDef {
    id: "phone_aim",
    title: "Point 1: a board and an aim",
    result: "A board standing on the ground, and a small aim ball that rules will move.",
    group: Group::Game,
    practice: Some(&practice::PHONE_READY),
    steps: &[
        Step {
            name: "Add the board",
            how: "In the Inspector on the right, under Add a shape, pick Cube in the list and press Add. Then type Board in Name, at the top of the Inspector.",
            sign: Sign::When("there is a model called Board", |a| {
                model(a, "Board").is_some()
            }),
            place: with(Mode::Model, Tool::Look),
        },
        Step {
            name: "Make it big",
            how: "In the Inspector, open Place, turn and size. Type 10 in the x box after Size, and 6 in the y box.",
            sign: Sign::When("the Board is resized", |a| resized(a, "Board")),
            place: with(Mode::Model, Tool::Look),
        },
        Step {
            name: "Make it thin",
            how: "Type 0.3 in the z box after Size, in the Inspector.",
            sign: Sign::When("the Board is thin", |a| {
                model(a, "Board").is_some_and(|m| m.transform.scale.z < 0.5)
            }),
            place: with(Mode::Model, Tool::Look),
        },
        Step {
            name: "Stand it on the ground",
            how: "Press Move in the Tool shelf (key W). In the 3D view, drag the board's green arrow up 2.5 metres and its blue arrow away from other games. Then press F to look at it.",
            sign: Sign::When(
                "the Board stands on the ground, clear of everything else",
                |a| {
                    model(a, "Board").is_some_and(|m| m.transform.translation.y >= 2.5)
                        && clear_of_others(a, "Board", 3.0)
                },
            ),
            place: with(Mode::Model, Tool::Move),
        },
        Step {
            name: "Add the aim",
            how: "In the Inspector, under Add a shape, pick Ball (rings) in the list and press Add. Then type Aim in Name, at the top of the Inspector.",
            sign: Sign::When("there is a model called Aim", |a| model(a, "Aim").is_some()),
            place: with(Mode::Model, Tool::Look),
        },
        Step {
            name: "Make it small",
            how: "In the Inspector, under Place, turn and size, type 0.4 in the x, y and z boxes after Size.",
            sign: Sign::When("the Aim is resized", |a| resized(a, "Aim")),
            place: with(Mode::Model, Tool::Look),
        },
        Step {
            name: "Let rules move it",
            how: "Lower down in the Inspector, open Physics and press Moved by logic: your boxes move it, and it still touches things.",
            sign: Sign::When("the Aim is moved by logic", |a| {
                physics_of(a, "Aim").is_some_and(|s| s.moves == tf_physics::Moves::MovedByLogic)
            }),
            place: with(Mode::Model, Tool::Look),
        },
        Step {
            name: "Give the aim rules",
            how: "Press Logic list at the top left. Pick Model: Aim in the Game rules on list under it, then press Add a behaviour.",
            sign: Sign::When("the Aim has rules open", |a| rules_on(a, "Aim")),
            place: at(Mode::Logic),
        },
    ],
};

pub const PHONE_AIM_BOARD: GuideDef = GuideDef {
    id: "phone_aim_board",
    title: "Point 2: keep the aim on the board",
    result: "Rules that put the aim at a thing's position every step.",
    group: Group::Game,
    practice: Some(&practice::AIM_READY),
    steps: &[
        Step {
            name: "Open the aim's rules",
            how: "Press Logic list at the top left. Pick Model: Aim (1) in the Game rules on list under it: (1) is its one behaviour. Its rules open on the canvas.",
            sign: Sign::When("the Aim's rules are open in Logic mode", |a| {
                rules_shown(a, "Aim")
            }),
            place: at(Mode::Logic),
        },
        Step {
            name: "Add an Every step box",
            how: "Press Boxes, next to Logic list. Under When, click Every step. Its box appears on the canvas in the middle.",
            sign: Sign::When("the rules have an Every step box", |a| {
                has_box(a, "Every step")
            }),
            place: at(Mode::Logic),
        },
        Step {
            name: "Add a Set position box",
            how: "Click Search boxes, under Add a box, and type set position. Then click Set position in the list under it.",
            sign: Sign::When("the rules have a Set position box", |a| {
                has_box(a, "Set position")
            }),
            place: at(Mode::Logic),
        },
        Step {
            name: "Add a Find by name box",
            how: "Type find by name in Search boxes, in place of set position. Then click Find by name in the list under it.",
            sign: Sign::When("the rules have a Find by name box", |a| {
                has_box(a, "Find by name")
            }),
            place: at(Mode::Logic),
        },
        Step {
            name: "Add a Position of box",
            how: "Type position of in Search boxes, in place of find by name. Then click Position of in the list under it.",
            sign: Sign::When("the rules have a Position of box", |a| {
                has_box(a, "Position of")
            }),
            place: at(Mode::Logic),
        },
        Step {
            name: "Add an Add box",
            how: "Type add in Search boxes, in place of position of. Then click Add, the box that adds A and B, in the list under it.",
            sign: Sign::When("the rules have an Add box", |a| has_box(a, "Add")),
            place: at(Mode::Logic),
        },
        Step {
            name: "Link when and what",
            how: "Press Tidy up, above the canvas. Drag from Then, right of Every step, to Go, left of Set position. Then from Thing, right of Find by name, to Thing, left of Position of.",
            sign: Sign::When(
                "Every step is linked to Set position, and Find by name to Position of",
                |a| {
                    linked(a, "Every step", "Set position", "")
                        && linked(a, "Find by name", "Position of", "")
                },
            ),
            place: at(Mode::Logic),
        },
        Step {
            name: "Link where",
            how: "On the canvas, drag from Position, right of Position of, to A, left of Add. Then drag from Sum, right of Add, to To, left of Set position.",
            sign: Sign::When("Position of goes through Add into Set position", |a| {
                linked(a, "Position of", "Add", "") && linked(a, "Add", "Set position", "")
            }),
            place: at(Mode::Logic),
        },
    ],
};

pub const PHONE_AIM_ACROSS: GuideDef = GuideDef {
    id: "phone_aim_across",
    title: "Point 3: move the aim with the pointer",
    result: "The aim moves across the board as you turn the phone.",
    group: Group::Game,
    practice: Some(&practice::AIM_ON_BOARD),
    steps: &[
        Step {
            name: "Open the aim's rules",
            how: "Press Logic list at the top left. Pick Model: Aim (1) in the Game rules on list under it, then press Tidy up, above the canvas.",
            sign: Sign::When("the Aim's rules are open, every box showing", |a| {
                rules_shown(a, "Aim") && all_boxes_show(a)
            }),
            place: at(Mode::Logic),
        },
        Step {
            name: "Find the board",
            how: "Click the title of the Find by name box on the canvas. In the Inspector on the right, pick Board in the Object list.",
            sign: Sign::When("Find by name finds the Board", |a| {
                finds(a, "Find by name", "Board")
            }),
            place: at(Mode::Logic),
        },
        Step {
            name: "Add a Phone pointer box",
            how: "Press Boxes, next to Logic list. Type phone pointer in Search boxes and click Phone pointer in the list under it.",
            sign: Sign::When("the rules have a Phone pointer box", |a| {
                has_box(a, "Phone pointer")
            }),
            place: at(Mode::Logic),
        },
        Step {
            name: "Add a Lerp box",
            how: "Type lerp in Search boxes, in place of phone pointer. Then click Lerp in the list under it.",
            sign: Sign::When("the rules have a Lerp box", |a| has_box(a, "Lerp")),
            place: at(Mode::Logic),
        },
        Step {
            name: "Add a Position box",
            how: "Type position in Search boxes, in place of lerp. Then click Position, the first box in the list under it.",
            sign: Sign::When("the rules have a Position box", |a| has_box(a, "Position")),
            place: at(Mode::Logic),
        },
        Step {
            name: "Pointer across",
            how: "Press Tidy up, above the canvas. Drag from X, right of Phone pointer, to T, left of Lerp. Then from Result, right of Lerp, to X, left of Position.",
            sign: Sign::When("Phone pointer goes through Lerp into Position", |a| {
                linked(a, "Phone pointer", "Lerp", "") && linked(a, "Lerp", "Position", "")
            }),
            place: at(Mode::Logic),
        },
        Step {
            name: "Add it to the board's place",
            how: "On the canvas, drag from Position, the dot right of the Position box, to B, left of Add.",
            sign: Sign::When("Position is linked to Add", |a| {
                linked(a, "Position", "Add", "")
            }),
            place: at(Mode::Logic),
        },
        Step {
            name: "From left edge to right",
            how: "Click the title of the Lerp box on the canvas. In the Inspector on the right, type -4 in A and 4 in B.",
            sign: Sign::When("Lerp goes from -4 to 4", |a| {
                typed(a, "Lerp", 0, -4.0) && typed(a, "Lerp", 1, 4.0)
            }),
            place: at(Mode::Logic),
        },
    ],
};

pub const PHONE_AIM_UP: GuideDef = GuideDef {
    id: "phone_aim_up",
    title: "Point 4: up and down too",
    result: "The aim follows where the phone points, across and up the board.",
    group: Group::Game,
    practice: Some(&practice::AIM_ACROSS),
    steps: &[
        Step {
            name: "Open the aim's rules",
            how: "Press Logic list at the top left. Pick Model: Aim (1) in the Game rules on list under it, then press Tidy up, above the canvas.",
            sign: Sign::When("the Aim's rules are open, every box showing", |a| {
                rules_shown(a, "Aim") && all_boxes_show(a)
            }),
            place: at(Mode::Logic),
        },
        Step {
            name: "Add another Lerp box",
            how: "Press Boxes, next to Logic list. Type lerp in Search boxes and click Lerp in the list under it.",
            sign: Sign::When("the rules have two Lerp boxes", |a| {
                a.logic.current().is_some_and(|b| {
                    b.graph
                        .nodes()
                        .iter()
                        .filter(|n| n.kind.op.word().title == "Lerp")
                        .count()
                        >= 2
                })
            }),
            place: at(Mode::Logic),
        },
        Step {
            name: "Pointer up",
            how: "Press Tidy up. Drag from Y, right of Phone pointer, to T, left of the new Lerp. Then from Result, right of the new Lerp, to Y, left of Position.",
            sign: Sign::When("Phone pointer's Y goes through a Lerp into Position", |a| {
                a.logic.current().is_some_and(|b| {
                    let g = &b.graph;
                    g.links().iter().any(|l| {
                        l.from.pin == 1
                            && g.node(l.from.node)
                                .is_some_and(|n| n.kind.op.word().title == "Phone pointer")
                    }) && g.links().iter().any(|l| {
                        l.to.pin == 1
                            && g.node(l.to.node)
                                .is_some_and(|n| n.kind.op.word().title == "Position")
                    })
                })
            }),
            place: at(Mode::Logic),
        },
        Step {
            name: "From bottom to top",
            how: "Click the title of the new Lerp box on the canvas. In the Inspector on the right, type 0 in A and 5.5 in B.",
            sign: Sign::When("a Lerp goes up to 5.5", |a| typed(a, "Lerp", 1, 5.5)),
            place: at(Mode::Logic),
        },
        Step {
            name: "In front of the board",
            how: "Click the title of the Position box on the canvas. In the Inspector on the right, type 0.4 in Z, so the aim sits in front.",
            sign: Sign::When("Position has 0.4 in Z", |a| typed(a, "Position", 2, 0.4)),
            place: at(Mode::Logic),
        },
        Step {
            name: "Try it",
            how: "Press Play at the top. Press Phones, next to Stop, and drag Turn right and Tip away: the aim moves across and up the board.",
            sign: Sign::Playing,
            place: None,
        },
    ],
};

pub const PHONE_TARGETS: GuideDef = GuideDef {
    id: "phone_targets",
    title: "Point 5: a target that pops",
    result: "A target on the board that buzzes and pops when the aim touches it.",
    group: Group::Game,
    practice: Some(&practice::AIM_DONE),
    steps: &[
        Step {
            name: "Add a target",
            how: "Press Stop at the top if the game is playing. In the Inspector, under Add a shape, pick Ball (rings) in the list and press Add. Then type Target in Name.",
            sign: Sign::When("there is a model called Target", |a| {
                model(a, "Target").is_some()
            }),
            place: with(Mode::Model, Tool::Look),
        },
        Step {
            name: "Put it on the board",
            how: "Press Move in the Tool shelf (key W). In the 3D view, drag the target's arrows until it sits on the board, a little in front.",
            sign: Sign::When("the Target is in front of the Board", |a| {
                match (model(a, "Target"), model(a, "Board")) {
                    (Some(t), Some(b)) => {
                        let (t, b) = (t.transform.translation, b.transform.translation);
                        (t.x - b.x).abs() < 5.0 && t.y < 6.0 && (t.z - b.z).abs() < 1.5
                    }
                    _ => false,
                }
            }),
            place: with(Mode::Model, Tool::Move),
        },
        Step {
            name: "Let the aim in",
            how: "In the Inspector, open Physics and tick Trigger zone. The aim passes into a trigger zone instead of bumping it.",
            sign: Sign::When("the Target is a trigger zone", |a| {
                physics_of(a, "Target").is_some_and(|s| s.trigger_zone)
            }),
            place: with(Mode::Model, Tool::Move),
        },
        Step {
            name: "Give the target rules",
            how: "Press Logic list at the top left. Pick Model: Target in the Game rules on list under it, then press Add a behaviour.",
            sign: Sign::When("the Target has rules open", |a| rules_on(a, "Target")),
            place: at(Mode::Logic),
        },
        Step {
            name: "Add the first two boxes",
            how: "Press Boxes and click When something enters, under When. Then type buzz phone in Search boxes and click Buzz phone.",
            sign: Sign::When("the rules have When something enters and Buzz phone", |a| {
                has_box(a, "When something enters") && has_box(a, "Buzz phone")
            }),
            place: at(Mode::Logic),
        },
        Step {
            name: "Add a Destroy box",
            how: "Type destroy in Search boxes, in place of buzz phone. Then click Destroy in the list under it.",
            sign: Sign::When("the rules have a Destroy box", |a| has_box(a, "Destroy")),
            place: at(Mode::Logic),
        },
        Step {
            name: "Buzz, then pop",
            how: "On the canvas, drag from Then, right of When something enters, to Go, left of Buzz phone. Then from Then, right of Buzz phone, to Go, left of Destroy.",
            sign: Sign::When(
                "When something enters goes through Buzz phone to Destroy",
                |a| {
                    linked(a, "When something enters", "Buzz phone", "")
                        && linked(a, "Buzz phone", "Destroy", "")
                },
            ),
            place: at(Mode::Logic),
        },
    ],
};

pub const PHONE_TARGETS_MORE: GuideDef = GuideDef {
    id: "phone_targets_more",
    title: "Point 6: more targets, then play",
    result: "Three targets on the board, each with the same rules, to pop by pointing.",
    group: Group::Game,
    practice: Some(&practice::TARGET_READY),
    steps: &[
        Step {
            name: "Copy the target",
            how: "Click Target in the In the scene list on the left. In the Inspector, press Duplicate (or Ctrl+D) to copy it. The copy keeps the target's rules.",
            sign: Sign::When("there are two targets", |a| how_many(a, "Target") >= 2),
            place: with(Mode::Model, Tool::Move),
        },
        Step {
            name: "Move the copy along",
            how: "In the 3D view, drag the copy's red arrow about 2.5 metres left, so the two targets sit apart on the board.",
            sign: Sign::When("the targets stand apart", |a| {
                how_many(a, "Target") >= 2 && spread_out(a, "Target", 1.5)
            }),
            place: with(Mode::Model, Tool::Move),
        },
        Step {
            name: "Make one more",
            how: "Press Duplicate in the Inspector again, then drag the new copy's red arrow another 2.5 metres left.",
            sign: Sign::When("three targets stand apart", |a| {
                how_many(a, "Target") >= 3 && spread_out(a, "Target", 1.5)
            }),
            place: with(Mode::Model, Tool::Move),
        },
        Step {
            name: "Play it",
            how: "Press Play at the top. Press Phones, next to Stop, and drag Turn right and Tip away to point the aim at each target. Each one buzzes and pops.",
            sign: Sign::Playing,
            place: None,
        },
    ],
};

// ---- Looks, effects, sound and pictures -----------------------------------------

pub const PAINTED_LOOK: GuideDef = GuideDef {
    id: "painted_look",
    title: "Give the scene a painted look",
    result: "The whole scene drawn in a style such as ink on paper or soft toon, in the editor and while you play.",
    group: Group::Pictures,
    practice: Some(&practice::HILLS),
    steps: &[
        Step {
            name: "Open the look",
            how: "Press Scene in the row of modes, then Look in the Scene list on the left.",
            sign: Sign::When("Look is picked in the Scene list", |a| {
                a.selected == SceneItem::Look
            }),
            place: at(Mode::Scene),
        },
        Step {
            name: "Pick a style",
            how: "In the Inspector, press Ink on paper or Soft toon. You can undo this.",
            sign: Sign::Change(Part::Look, "Look:"),
            place: at(Mode::Scene),
        },
        Step {
            name: "Compare",
            how: "Beside Show in the Inspector, press Before to see the scene without the look, then After to see it again. Then press Next step.",
            sign: Sign::You,
            place: at(Mode::Scene),
        },
        Step {
            name: "Make it yours",
            how: "In the Inspector, open Bands, lines and paper and drag Outline width or Light bands.",
            sign: Sign::Change(Part::Look, "changed"),
            place: at(Mode::Scene),
        },
        Step {
            name: "See it while you play",
            how: "Press Play in the top bar (F5). The game is drawn in the same style, and so is a game you build. Press F5 again to stop.",
            sign: Sign::Playing,
            place: None,
        },
    ],
};

pub const MAKE_AN_EFFECT: GuideDef = GuideDef {
    id: "make_an_effect",
    title: "Make an effect",
    result: "A particle effect such as sparks or smoke, changed to suit you and saved as a file.",
    group: Group::Pictures,
    practice: None,
    steps: &[
        Step {
            name: "Go to Effects",
            how: "Press Effects in the row of modes. The middle shows the effect on a small stage.",
            sign: Sign::Mode(Mode::Effects),
            place: at(Mode::Effects),
        },
        Step {
            name: "Start from a preset",
            how: "In the Inspector, open Start from a preset and press Sparks. Press Apply in the middle of the window (Enter) to use it, or Add to my effect to keep what you had too.",
            sign: Sign::Change(Part::Effect, ""),
            place: at(Mode::Effects),
        },
        Step {
            name: "Change it",
            how: "The picked emitter's settings are in the Inspector. Open How they look to change the colour, or How they move for the speed. Press Start again at the top of the Inspector to watch it from the beginning.",
            sign: Sign::Change(Part::Effect, "Changed"),
            place: at(Mode::Effects),
        },
        Step {
            name: "Save the effect",
            how: "In the Inspector, open Files and press Save effect... Give it a name: it is saved as a .tfx.json file, and Open effect... brings it back. Then press Next step.",
            sign: Sign::You,
            place: at(Mode::Effects),
        },
    ],
};

pub const SCENE_SOUND: GuideDef = GuideDef {
    id: "scene_sound",
    title: "Add sound to a scene",
    result: "A scene with a placed sound, weather sound, and a sound on the Timeline that goes into movies.",
    group: Group::Pictures,
    practice: Some(&practice::HILLS),
    steps: &[
        Step {
            name: "Add a sound",
            how: "Press Model in the row of modes, then Look around in the Tool shelf (key 1). Press Add a sound... in the Inspector and pick a WAV, OGG, MP3 or FLAC file. You can undo it.",
            sign: Sign::Change(Part::Sound, ""),
            place: with(Mode::Model, Tool::Look),
        },
        Step {
            name: "Move it",
            how: "With the sound picked, choose Move in the Tool shelf (W) and drag the arrows in the 3D view. Each drag is one undo step. Then press Next step.",
            sign: Sign::You,
            place: with(Mode::Model, Tool::Move),
        },
        Step {
            name: "Set how far it reaches",
            how: "In the Inspector, drag Full volume within and Silent beyond. The two rings in the 3D view show them. Press Play at the top of the Inspector to hear it. Then press Next step.",
            sign: Sign::You,
            place: at(Mode::Model),
        },
        Step {
            name: "Hear the weather sound",
            how: "Press Sky and Weather in the row of modes and open Sound in the Inspector. Weather sound is ticked from the start: it follows rain, wind, nearby water and the time of day. Untick it for silence.",
            sign: Sign::Mode(Mode::SkyWeather),
            place: at(Mode::SkyWeather),
        },
        Step {
            name: "Put a sound on the Timeline",
            how: "Press Animate. In the Inspector, open Add a track and add a Sound track, then press Add a sound file... with the play head where it should start. Render movie puts the sound into the MP4.",
            sign: Sign::Change(Part::Timeline, "Added the sound"),
            place: at(Mode::Animate),
        },
    ],
};

pub const MAKE_A_SOUND: GuideDef = GuideDef {
    id: "make_a_sound",
    title: "Make a sound",
    result: "A short game sound such as a coin pickup, saved in the Library, for a Play a sound box or a placed sound.",
    group: Group::Pictures,
    practice: None,
    steps: &[
        Step {
            name: "Pick a preset",
            how: "Press Sound in the row of modes. A new sound starts as Pickup, which suits a coin. For another kind, press a preset under Start from in the Inspector, such as Jump. It plays straight away. You can undo it.",
            sign: Sign::Mode(Mode::Sound),
            place: at(Mode::Sound),
        },
        Step {
            name: "Change two sliders",
            how: "In the Inspector, drag Pitch. Then open Timing and drag Fade out. The sound plays again when you let go of a slider.",
            sign: Sign::Change(Part::Sound, ""),
            place: at(Mode::Sound),
        },
        Step {
            name: "Vary it",
            how: "In the Inspector, press Vary for a sound that is nearly the same, or Randomise for a new one of the same kind. Ctrl+Z goes back.",
            sign: Sign::Change(Part::Sound, ""),
            place: at(Mode::Sound),
        },
        Step {
            name: "Save it to the Library",
            how: "In the Inspector under Save, type a name in Name, such as Coin, and press Save to Library. If you made it before, that button says Save over the Library sound. Play a sound boxes find it by this name.",
            sign: Sign::Said("Saved"),
            place: at(Mode::Sound),
        },
        Step {
            name: "Use it in the scene",
            how: "In Logic mode, a Play a sound box plays it when something happens. In Model mode, Add a Library sound places it in the world, and Animate mode puts it on a Sound track.",
            sign: Sign::You,
            place: None,
        },
    ],
};

pub const RENDER_PICTURES: GuideDef = GuideDef {
    id: "render_pictures",
    title: "Render icons and store pictures",
    result: "Item icons, card art, sprite sheets or store pictures of your objects, saved as PNG files.",
    group: Group::Pictures,
    practice: None,
    steps: &[
        Step {
            name: "Pick Render images",
            how: "Press Scene in the row of modes, then Render images in the Tool shelf (key 4).",
            sign: Sign::Tool(Tool::RenderImages),
            place: with(Mode::Scene, Tool::RenderImages),
        },
        Step {
            name: "Pick what to picture",
            how: "Click objects in the Library on the left to highlight them, such as Pine tree, then Ctrl+click Boulder. Then press Next step.",
            sign: Sign::You,
            place: with(Mode::Scene, Tool::RenderImages),
        },
        Step {
            name: "Choose the kind of picture",
            how: "In the Inspector, press Item icons and tick 256 px. Draw an outline and Drop shadow help icons read at a small size. Then press Next step.",
            sign: Sign::You,
            place: with(Mode::Scene, Tool::RenderImages),
        },
        Step {
            name: "Look before saving",
            how: "Press Preview in the Inspector. The pictures show in the Inspector, and nothing is saved yet.",
            sign: Sign::When(
                "the bottom bar says the preview is being made or ready",
                |a| {
                    a.message.starts_with("Making a preview")
                        || a.message.starts_with("Preview ready")
                },
            ),
            place: with(Mode::Scene, Tool::RenderImages),
        },
        Step {
            name: "Save them",
            how: "Press Save pictures in the Inspector. They go to exports/art; for another folder, open More settings and press Choose… beside Folder. The bottom bar says where they went.",
            sign: Sign::When(
                "the bottom bar says the pictures are being saved or saved",
                |a| {
                    a.message.starts_with("Saving pictures")
                        || (a.message.starts_with("Saved ") && a.message.contains("picture"))
                },
            ),
            place: with(Mode::Scene, Tool::RenderImages),
        },
    ],
};

// ---- Save and check your game -------------------------------------------------------

pub const SAVE_AND_OPEN: GuideDef = GuideDef {
    id: "save_and_open",
    title: "Save, open and get work back",
    result: "Your scene saved as one file, opened again, and how TerraForge keeps work you didn't save.",
    group: Group::Files,
    practice: None,
    steps: &[
        Step {
            name: "Save the scene",
            how: "Press File in the top bar, then Save scene (Ctrl+S), and give it a name. The top bar then says Saved, near Settings.",
            sign: Sign::Said("Saved the scene to"),
            place: None,
        },
        Step {
            name: "Make a change",
            how: "Change anything, such as a weather preset in Sky and Weather. The top bar says Not saved, and TerraForge keeps a copy in the autosave folder every few minutes.",
            sign: Sign::When("there are changes not saved", |a| a.has_unsaved_changes()),
            place: None,
        },
        Step {
            name: "Open a scene",
            how: "Press File, then Open scene... (Ctrl+O), and pick your scene. Changes you didn't save go to the autosave first, and File > Open an autosave... brings them back.",
            sign: Sign::Said("Opened"),
            place: None,
        },
        Step {
            name: "Pick up next time",
            how: "Press View in the top bar, then Where you left off. It shows your scene, mode and guide, with a note for next time, and opens by itself when TerraForge starts.",
            sign: Sign::When("Where you left off is open", |a| a.left_off_open),
            place: None,
        },
    ],
};

pub const AI_AGENT: GuideDef = GuideDef {
    id: "ai_agent",
    title: "Let an AI agent help you build",
    result: "An AI app such as Claude working in your open window, with each of its changes in History, marked AI, for you to keep or undo.",
    group: Group::Files,
    practice: None,
    steps: &[
        Step {
            name: "Open Settings",
            how: "Press Settings at the right end of the top bar.",
            sign: Sign::When("Settings is open", |a| a.settings_open),
            place: None,
        },
        Step {
            name: "Let AI agents in",
            how: "Tick Let AI agents work in this window, under Comfort. Only programs on this computer can join, and you can untick it any time.",
            sign: Sign::When("the setting is on", |a| a.settings.ai_agents),
            place: None,
        },
        Step {
            name: "Add Terra Forge to your AI app",
            how: "In your AI app, add Terra Forge as a connector: the program with --mcp after it. docs/MCP.md has the lines for Claude Desktop and Claude Code. Then restart the AI app.",
            sign: Sign::You,
            place: None,
        },
        Step {
            name: "Ask for something small",
            how: "Ask the AI app something like \"add a cube in front of the player\". A purple bar says an agent is working, and the change shows in History with a purple AI mark.",
            sign: Sign::When("an AI agent changed the scene", |a| {
                a.history.recent().any(|l| l.starts_with("AI: "))
            }),
            place: None,
        },
        Step {
            name: "Keep it or take it back",
            how: "Press Undo in the top bar (Ctrl+Z) to take the agent's change back, as you would your own. Stop in the purple bar cuts the agent off.",
            sign: Sign::When("an AI change is undone", |a| {
                a.history.upcoming().any(|l| l.starts_with("AI: "))
            }),
            place: None,
        },
    ],
};

pub const SEND_TO_ENGINE: GuideDef = GuideDef {
    id: "send_to_engine",
    title: "Send your scene to a game engine",
    result: "Your scene as a .glb file, or as a ready folder for Godot, Unreal or USD. Unity has its own companion.",
    group: Group::Engines,
    practice: Some(&practice::HILLS),
    steps: &[
        Step {
            name: "Go to Scene mode",
            how: "Press Scene in the row of modes. The File menu has every export for the whole scene.",
            sign: Sign::Mode(Mode::Scene),
            place: at(Mode::Scene),
        },
        Step {
            name: "Export the whole scene",
            how: "Press File in the top bar, then Export whole scene (.glb). Blender, Godot, Unreal and Unity (with glTFast) open it. The bottom bar says where it went.",
            sign: Sign::Said("Saved"),
            place: at(Mode::Scene),
        },
        Step {
            name: "Or a folder for your engine",
            how: "Press File, then Export scene for Godot, Export scene for Unreal or Export scene as USD (.usda). The folder has a note on how to open it.",
            sign: Sign::Said("Saved the ground and"),
            place: at(Mode::Scene),
        },
        Step {
            name: "Unity",
            how: "Add the TerraForge companion package to your Unity project, then in Unity open TerraForge > Open TerraForge window. Its Start here page takes it from there. Then press Next step.",
            sign: Sign::You,
            place: None,
        },
    ],
};

pub const CHECK_PERFORMANCE: GuideDef = GuideDef {
    id: "check_performance",
    title: "Check your scene fits a phone",
    result: "Lights that show whether the view fits a phone, one change made from the advice, and a budget of your own.",
    group: Group::Files,
    practice: None,
    steps: &[
        Step {
            name: "Open Performance",
            how: "Press Ctrl+Shift+P, Help > Performance or the small light next to Notices in the bottom bar. It opens as a tab beside Guide at the foot of the left column. Press Guide to see these steps again.",
            sign: Sign::Said("Performance is open"),
            place: None,
        },
        Step {
            name: "Pick Phone",
            how: "In the Performance tab, press Phone next to Will this view fit on. Picking a target goes in the undo list, so Ctrl+Z picks the one before.",
            sign: Sign::When("Phone is picked", |a| {
                a.perf.budgets.picked().name == "Phone"
            }),
            place: None,
        },
        Step {
            name: "Read the lights",
            how: "Each count has a light and a word: Fine, Close or Over. Hover a count to see what it means. Move the camera: the counts follow what a game camera there would see. Then press Next step.",
            sign: Sign::You,
            place: None,
        },
        Step {
            name: "Follow one piece of advice",
            how: "When a light says Over, the box under it names the biggest causes and what to do. For example, pick Far scenery detail levels for a model in Prepare models, and watch the light change. Then press Next step.",
            sign: Sign::You,
            place: with(Mode::Scene, Tool::Prepare),
        },
        Step {
            name: "Change a budget",
            how: "In the Performance tab, open Change the budgets and drag one number. The lights move with it. Ctrl+Z undoes it, and Reset to the starting numbers puts every number back.",
            sign: Sign::Change(Part::Budgets, "budget"),
            place: None,
        },
    ],
};

pub const PLAYTEST: GuideDef = GuideDef {
    id: "playtest",
    title: "Play-test and save your game",
    result: "A game with nothing to fix, played from start to end, running smoothly and saved.",
    group: Group::Files,
    practice: None,
    steps: &[
        Step {
            name: "Check the rules",
            how: "Press Logic in the row of modes. Things to fix, in the strip under the canvas, names any box with a missing link or pick. Pick each set of rules under Game rules on, such as The whole scene, and fix what it lists.",
            sign: Sign::When("the game rules have nothing to fix", |a| {
                a.mode == Mode::Logic && crate::build_game::rules_to_fix(a) == 0
            }),
            place: at(Mode::Logic),
        },
        Step {
            name: "Play it start to end",
            how: "Press Play in the top bar (F5), start from the main menu and play as a player would: win once and lose once. Anything that goes wrong is listed in Notices, at the bottom right.",
            sign: Sign::Playing,
            place: None,
        },
        Step {
            name: "Check it runs smoothly",
            how: "Press Ctrl+Shift+P: Performance opens as a tab beside Guide. Each count says Fine, Close or Over for the computer you pick, and the box under Over says how to fix it. Press Guide to come back here.",
            sign: Sign::Said("Performance is open"),
            place: None,
        },
        Step {
            name: "Save the scene",
            how: "Press File in the top bar, then Save scene (Ctrl+S). The top bar says Saved.",
            sign: Sign::Said("Saved the scene to"),
            place: None,
        },
    ],
};

/// A finished game to play, read and change: beginners learn fastest by
/// changing something that already works.
pub const LOOK_INSIDE: GuideDef = GuideDef {
    id: "look_inside",
    title: "Look inside a finished game",
    result: "You have played Coin hunt and seen its coins' rules, its score and its screens.",
    group: Group::Game,
    practice: Some(&practice::COIN_HUNT),
    steps: &[
        Step {
            name: "Play it first",
            how: "Press Play in the top bar (F5), then Play on the menu. Walk into the gold coins: five coins win, and a 60 second clock loses.",
            sign: Sign::Playing,
            place: None,
        },
        Step {
            name: "Stop playing",
            how: "Press F5 or Esc, or Stop in the top bar. Everything is back as it was.",
            sign: Sign::When("Play stops", |a| !a.playing()),
            place: None,
        },
        Step {
            name: "See a coin's rules",
            how: "Press Logic in the row of modes and pick Model: Coin under Game rules on. Its boxes say: when the player walks in, play the Coin sound, tell the scene, then go.",
            sign: Sign::When("a coin's rules are open in Logic", |a| {
                a.mode == Mode::Logic
                    && a.logic
                        .owner
                        .as_deref()
                        .is_some_and(|o| o.starts_with("model:"))
            }),
            place: at(Mode::Logic),
        },
        Step {
            name: "See how the score counts",
            how: "Pick The whole scene under Game rules on. When a Coin message arrives, Change variable adds 1 to Score. At 5, Show screen shows You win.",
            sign: Sign::When("the scene's rules are open in Logic", |a| {
                a.mode == Mode::Logic && a.logic.owner.as_deref() == Some(tf_logic::SCENE)
            }),
            place: at(Mode::Logic),
        },
        Step {
            name: "See the screens",
            how: "Press Menus and HUD in the row of modes. The HUD shows Coins: {Score}, and You win and Time's up are the screens the rules show.",
            sign: Sign::Mode(Mode::GameUi),
            place: at(Mode::GameUi),
        },
        Step {
            name: "Change something and try it",
            how: "Change anything, such as 60 in Seconds on Start timer in Logic, then press Play to see what it does. This is a copy, so your own scenes are kept.",
            sign: Sign::Playing,
            place: None,
        },
    ],
};

pub const BUILD_GAME: GuideDef = GuideDef {
    id: "build_game",
    title: "Build your game",
    result: "A folder with your game in it that anyone can run on a computer like this one, with no Terra Forge needed.",
    group: Group::Files,
    practice: None,
    steps: &[
        Step {
            name: "Open Build your game",
            how: "Press File > Build your game... It opens as a tab beside Guide at the foot of the left column. Press Guide to see these steps again.",
            sign: Sign::When("Build your game is open", |a| a.build.open),
            place: None,
        },
        Step {
            name: "Name it and pick an icon",
            how: "In the Build tab, type your game's name in Game name, such as Coin hunt. Press Choose... beside Icon for a square PNG picture, or keep Terra Forge's. Pick Full screen or In a window.",
            sign: Sign::Change(Part::Build, ""),
            place: None,
        },
        Step {
            name: "Read Before you build",
            how: "Under Before you build, each line says Fine, Close or Over: the game rules, a screen shown at start, the sounds and scripts it needs, and how heavy the scene is. Fix anything Over, then press Next step.",
            sign: Sign::You,
            place: None,
        },
        Step {
            name: "Press Build game",
            how: "Press Build game in the Build tab. It makes a folder in builds, beside your scene, with the player program and your game in it. The bottom bar says where it went and how big it is.",
            sign: Sign::Said("Built"),
            place: None,
        },
        Step {
            name: "Play the built game",
            how: "Press Play the built game in the Build tab. It opens like any program, at your main menu. Give the whole folder to a friend: they need nothing else to play it.",
            sign: Sign::Said("Started"),
            place: None,
        },
    ],
};

// ---- Take it to another engine --------------------------------------------------

pub const SEND_TERRAIN_UNITY: GuideDef = GuideDef {
    id: "send_terrain_unity",
    title: "Send terrain to Unity",
    result: "The ground as a heightmap and paint pictures that a Unity Terrain can read.",
    group: Group::Engines,
    practice: Some(&practice::HILLS),
    steps: &[
        Step {
            name: "Go to Terrain mode",
            how: "Press Terrain in the row of modes.",
            sign: Sign::Mode(Mode::Terrain),
            place: at(Mode::Terrain),
        },
        Step {
            name: "Export for Unity",
            how: "Pick Look around in the Tool shelf (key 1). In the Inspector, open Heightmap files and press Export terrain for Unity, or use the File menu. The bottom bar says where the files went.",
            sign: Sign::Said("Saved the terrain to"),
            place: with(Mode::Terrain, Tool::Look),
        },
        Step {
            name: "Bring it into Unity",
            how: "In that folder, unity-import.txt has the settings for Unity's terrain import: the size, the height and how the bytes are laid out. The TerraForge companion package in Unity reads them for you. Press Next step.",
            sign: Sign::You,
            place: None,
        },
    ],
};

pub const SEND_MODEL_UNITY: GuideDef = GuideDef {
    id: "send_model_unity",
    title: "Send a model to Unity",
    result: "A model as an .fbx file Unity opens on its own, or a Library model sent straight to your Unity project.",
    group: Group::Engines,
    practice: Some(&practice::CUBE),
    steps: &[
        Step {
            name: "Go to Model mode",
            how: "Press Model in the row of modes and click the model to send in the In the scene list on the left.",
            sign: Sign::Mode(Mode::Model),
            place: at(Mode::Model),
        },
        Step {
            name: "Export it as .fbx",
            how: "In the Inspector, open Export and press Export for Unity (.fbx). Drag the file into Unity's Assets.",
            sign: Sign::Said("Saved"),
            place: at(Mode::Model),
        },
        Step {
            name: "Or send a Library model",
            how: "Press Scene in the row of modes, then Prepare models in the Tool shelf (key 3), and click a model in the Library on the left, such as Boulder.",
            sign: Sign::Tool(Tool::Prepare),
            place: with(Mode::Scene, Tool::Prepare),
        },
        Step {
            name: "Send it to the project",
            how: "In the Inspector, open Send to Unity and press Pick the Unity project. Then press Check what will be written, read the list, and press Send to Unity. Then press Next step.",
            sign: Sign::You,
            place: with(Mode::Scene, Tool::Prepare),
        },
    ],
};

pub const SEND_LOOKS_UNITY: GuideDef = GuideDef {
    id: "send_looks_unity",
    title: "Send textures and materials to Unity",
    result: "A material as a URP shader with its pictures, and a texture's pictures, for a Unity project.",
    group: Group::Engines,
    practice: None,
    steps: &[
        Step {
            name: "Go to Materials",
            how: "Press Materials in the row of modes. If the texture maker shows, press Materials at the top of the middle of the window.",
            sign: Sign::When("the Materials page is open", |a| {
                a.mode == Mode::Materials && !a.textures.open
            }),
            place: at(Mode::Materials),
        },
        Step {
            name: "Make or pick a material",
            how: "Press New material in the list on the left, or click one you made. You can undo this.",
            sign: Sign::Change(Part::Materials, "Made material"),
            place: at(Mode::Materials),
        },
        Step {
            name: "Export the material",
            how: "In the Inspector, open Export for Unity and press Export for Unity. The README in exports/unity_materials says how to set it up; it needs Unity's URP. Then press Next step.",
            sign: Sign::You,
            place: at(Mode::Materials),
        },
        Step {
            name: "Export a texture",
            how: "Press Textures at the top of the middle, then in the Inspector open Use it and press Export for Unity. A painted model's texture set is in Model mode, under Paint texture's Save for Unity.",
            sign: Sign::When("the Textures page is open", |a| {
                a.mode == Mode::Materials && a.textures.open
            }),
            place: at(Mode::Materials),
        },
    ],
};

pub const SEND_LOOK_AND_EFFECT_UNITY: GuideDef = GuideDef {
    id: "send_look_effect_unity",
    title: "Send a look and an effect to Unity",
    result: "The scene's painted look as look.json and a particle effect as Unity Particle Systems.",
    group: Group::Engines,
    practice: Some(&practice::HILLS),
    steps: &[
        Step {
            name: "Open the look",
            how: "Press Scene in the row of modes, then Look in the Scene list on the left.",
            sign: Sign::When("Look is picked in the Scene list", |a| {
                a.selected == SceneItem::Look
            }),
            place: at(Mode::Scene),
        },
        Step {
            name: "Pick a style",
            how: "In the Inspector, press Ink on paper or Soft toon. You can undo this.",
            sign: Sign::Change(Part::Look, "Look:"),
            place: at(Mode::Scene),
        },
        Step {
            name: "Export the look",
            how: "Press File in the top bar, then Export look for Unity (look.json). The TerraForge package in Unity draws the same style. Then press Next step.",
            sign: Sign::You,
            place: at(Mode::Scene),
        },
        Step {
            name: "Go to Effects",
            how: "Press Effects in the row of modes and start from a preset, such as Sparks.",
            sign: Sign::Mode(Mode::Effects),
            place: at(Mode::Effects),
        },
        Step {
            name: "Export the effect",
            how: "In the Inspector, open Files and press Export for Unity. It writes Unity Particle Systems with their pictures and shapes. The bottom bar says where it went. Then press Next step.",
            sign: Sign::You,
            place: at(Mode::Effects),
        },
    ],
};

pub const SEND_SHOT_UNITY: GuideDef = GuideDef {
    id: "send_shot_unity",
    title: "Send a character and a shot to Unity",
    result: "A timeline file Unity rebuilds as a Timeline, and the character with its skeleton and clips as a .glb file.",
    group: Group::Engines,
    practice: Some(&practice::HILLS),
    steps: &[
        Step {
            name: "Go to Animate mode",
            how: "Press Animate in the row of modes.",
            sign: Sign::Mode(Mode::Animate),
            place: at(Mode::Animate),
        },
        Step {
            name: "Start with a preset",
            how: "In the Inspector, press Slow push in, or use a shot you made. You can undo it.",
            sign: Sign::Change(Part::Timeline, ""),
            place: at(Mode::Animate),
        },
        Step {
            name: "Export the timeline",
            how: "In the Inspector, open Unity and press Export timeline for Unity. The folder holds timeline.json and the character.",
            sign: Sign::Said("Saved"),
            place: at(Mode::Animate),
        },
        Step {
            name: "Export the character alone",
            how: "In Characters and Rigging or Animate mode, press File in the top bar, then Export character for Unity (.glb). It holds the model, skeleton and clips. Then press Next step.",
            sign: Sign::You,
            place: None,
        },
    ],
};

pub const SEND_SCREENS: GuideDef = GuideDef {
    id: "send_screens",
    title: "Send menus and HUD to Godot and Unity",
    result: "Your game's screens as Godot scenes and as files the Unity companion builds a Canvas from.",
    group: Group::Engines,
    practice: Some(&practice::HILLS),
    steps: &[
        Step {
            name: "Make or open a screen",
            how: "Press Menus and HUD in the row of modes. Under Screens on the left, press Add a ready-made screen and pick Main menu, or use the screens you made.",
            sign: Sign::Change(Part::Screens, "Added the"),
            place: at(Mode::GameUi),
        },
        Step {
            name: "Export them",
            how: "Press File in the top bar, then Export game UI for Godot and Unity. It writes every screen to exports/game_ui.",
            sign: Sign::Said("Exported"),
            place: at(Mode::GameUi),
        },
        Step {
            name: "Open them in your engine",
            how: "In Godot, open the .tscn scenes in that folder. In Unity, the TerraForge companion's window builds a Canvas from them.",
            sign: Sign::You,
            place: None,
        },
    ],
};

/// Every guide, in the order the Help > Guides list shows them within a group.
pub const ALL: [&GuideDef; 66] = [
    &LOOK_INSIDE,
pub const ALL: [&GuideDef; 52] = [
pub const ALL: [&GuideDef; 58] = [
pub const ALL: [&GuideDef; 64] = [
    &NEW_TERRAIN,
    &PAINT_GROUND,
    &BRING_IN_HEIGHTMAP,
    &LAKE_AND_RIVER,
    &SKY_AND_WEATHER,
    &PLANT_A_FOREST,
    &BIOMES,
    &COPY_THE_WORLD,
    &GAME_PROP,
    &GAME_READY,
    &PAINT_A_TEXTURE,
    &TEXTURE_FROM_BOXES,
    &MAKE_A_MATERIAL,
    &RIG_A_CHARACTER,
    &SHORT_SHOT,
    &WALK_AROUND,
    &FALL_AND_ROLL,
    &CHOOSE_PLAYER,
    &MAKE_A_COIN,
    &COIN_NOTICE,
    &COIN_GOES,
    &COIN_COUNT,
    &GAME_UI,
    &GAME_UI_START,
    &WIN_SCREENS,
    &WIN_AT_FIVE,
    &WIN_SHOWN,
    &WIN_LOSE,
    &PLACE_COINS,
    &RULE_IN_CSHARP,
    &PHONE_READY,
    &PHONE_MARBLE,
    &PHONE_MARBLE_GOAL,
    &PHONE_MARBLE_WALL,
    &PHONE_SAFE,
    &PHONE_SAFE_TWIST,
    &PHONE_SAFE_DOOR,
    &PHONE_SAFE_OPEN,
    &PHONE_SAFE_SPOT,
    &PHONE_BELL,
    &PHONE_BELL_STRENGTH,
    &PHONE_BELL_RING,
    &PHONE_AIM,
    &PHONE_AIM_BOARD,
    &PHONE_AIM_ACROSS,
    &PHONE_AIM_UP,
    &PHONE_TARGETS,
    &PHONE_TARGETS_MORE,
    &PAINTED_LOOK,
    &MAKE_AN_EFFECT,
    &SCENE_SOUND,
    &MAKE_A_SOUND,
    &RENDER_PICTURES,
    &SAVE_AND_OPEN,
    &AI_AGENT,
    &CHECK_PERFORMANCE,
    &PLAYTEST,
    &BUILD_GAME,
    &SEND_TO_ENGINE,
    &SEND_TERRAIN_UNITY,
    &SEND_MODEL_UNITY,
    &SEND_LOOKS_UNITY,
    &SEND_LOOK_AND_EFFECT_UNITY,
    &SEND_SHOT_UNITY,
    &SEND_SCREENS,
];
