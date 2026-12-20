//! Every built-in guide. Each one is one job of 3 to 6 steps, named for
//! what you make. The rules for writing one are in docs/GUIDES.md; tests in
//! `guide/tests.rs` check the length of each step and that every mode and
//! tool is in a guide, and `guide/runthrough.rs` presses the buttons each
//! guide names and checks every step ticks.

use super::practice;
use super::{Group, GuideDef, Part, Sign, Step, at, with};
use crate::app::{SceneItem, Tool};
use crate::layout::Mode;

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
            how: "Press Terrain in the top bar. Hold the right mouse button and use W A S D to fly around the ground.",
            sign: Sign::Mode(Mode::Terrain),
            place: at(Mode::Terrain),
        },
        Step {
            name: "Start flat or with hills",
            how: "In the Inspector, press New flat terrain or New hilly terrain. Check the preview, then press Apply. You can undo this. Terrain graph in the Tool shelf builds ground from linked steps instead.",
            sign: Sign::Change(Part::Ground, "Made a new"),
            place: at(Mode::Terrain),
        },
        Step {
            name: "Shape the ground",
            how: "Pick Sculpt ground in the Tool shelf. Use Raise and Lower for shape, then Smooth to soften it. Hold the left mouse button over the ground.",
            sign: Sign::Change(Part::Ground, ""),
            place: with(Mode::Terrain, Tool::Sculpt),
        },
        Step {
            name: "Save the scene",
            how: "Press File > Save scene (Ctrl+S) and give it a name, such as Coin hunt. Everything you make from here on is kept in this one file.",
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
            how: "Press Paint and Scatter in the top bar, then Paint ground in the Tool shelf (key 3).",
            sign: Sign::Tool(Tool::Paint),
            place: with(Mode::PaintScatter, Tool::Paint),
        },
        Step {
            name: "Paint a layer",
            how: "Under Layers in the Inspector, click Dirt. Hold the left mouse button over the ground and drag. Remove under the brush kinds takes it off again.",
            sign: Sign::Change(Part::GroundPaint, "Painted"),
            place: with(Mode::PaintScatter, Tool::Paint),
        },
        Step {
            name: "Add a layer of your own",
            how: "Open New layer, type a name such as Moss and press Add layer. A terrain can have up to 16 layers.",
            sign: Sign::Change(Part::GroundPaint, "Added layer"),
            place: with(Mode::PaintScatter, Tool::Paint),
        },
        Step {
            name: "Choose how it looks",
            how: "Open Chosen layer and pick a material, texture or A picture file under Looks like. You can undo this.",
            sign: Sign::Change(Part::MaterialUses, ""),
            place: with(Mode::PaintScatter, Tool::Paint),
        },
        Step {
            name: "Let the slopes paint for you",
            how: "Open Whole terrain and press Auto paint by slope. Check the preview, then press Apply. Steep ground gets rock, flat ground gets grass.",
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
            how: "Press Terrain in the top bar.",
            sign: Sign::Mode(Mode::Terrain),
            place: at(Mode::Terrain),
        },
        Step {
            name: "Say how high white is",
            how: "Open Heightmap files in the Inspector. Set Height of white (m): how high the whitest part of the picture stands. Black is 0 m.",
            sign: Sign::You,
            place: at(Mode::Terrain),
        },
        Step {
            name: "Bring it in",
            how: "Press Import heightmap (.raw or .png) and pick the file. Check the preview, then press Apply. You can undo this.",
            sign: Sign::Change(Part::Ground, "Imported"),
            place: at(Mode::Terrain),
        },
        Step {
            name: "Make it bigger if you need to",
            how: "Big worlds: set Detail to Full in Settings, pick a New terrain size such as 1025 x 1025 points, then New flat or New hilly terrain. TerraForge keeps big ground in chunks, so undo stays quick.",
            sign: Sign::You,
            place: at(Mode::Terrain),
        },
        Step {
            name: "Walk on it",
            how: "Press Play (F5) and walk with W A S D. Press F5 again to stop. Nothing you do while playing changes the ground.",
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
            how: "Press Terrain in the top bar, then Add a lake in the Tool shelf (key 3).",
            sign: Sign::Tool(Tool::Lake),
            place: with(Mode::Terrain, Tool::Lake),
        },
        Step {
            name: "Fill a valley with water",
            how: "Click low ground in the 3D view. The water fills up to where you clicked; the Inspector says how deep. Press Apply (Enter). You can undo this.",
            sign: Sign::Change(Part::Water, "Added Lake"),
            place: with(Mode::Terrain, Tool::Lake),
        },
        Step {
            name: "Draw a river into it",
            how: "Pick Draw a river (key 4). Click two or more points along the ground, ending in the lake, then press Apply. Dig a bed for it makes the river cut its own channel.",
            sign: Sign::Change(Part::Water, "Added River"),
            place: with(Mode::Terrain, Tool::River),
        },
        Step {
            name: "Change how the water looks",
            how: "Under Lakes and rivers in the Inspector, pick Lake 1, then press a look such as Clear pond.",
            sign: Sign::Change(Part::Water, "Changed"),
            place: at(Mode::Terrain),
        },
        Step {
            name: "Test the ripples",
            how: "Pick Test ripples (key 5) and click the water. Shift+click skips a stone across it. Ripples are only a test, so they never change the scene.",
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
            how: "Press Sky and Weather in the top bar.",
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
            how: "Drag Time of day, or open Time presets and press Sunset.",
            sign: Sign::Change(Part::Weather, ""),
            place: at(Mode::SkyWeather),
        },
        Step {
            name: "Add some wind",
            how: "Open Wind and drag Wind strength. Plants sway and the water gets waves.",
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
            how: "Press Paint and Scatter in the top bar, then Paint plants in the Tool shelf (key 6).",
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
            how: "Pick Scatter objects (key 4). Click Pine tree in the Library on the left, then drag over the ground. Density sets how close they grow.",
            sign: Sign::Change(Part::Objects, "Scattered"),
            place: with(Mode::PaintScatter, Tool::Scatter),
        },
        Step {
            name: "Erase what you don't want",
            how: "Pick Erase objects (key 5) and drag over objects to take them away. Ctrl+Z puts them back.",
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
            how: "Pick Paint and Scatter at the top, then Biomes in the Tool shelf (key 7).",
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
            how: "Pick a biome in the list. Under Where it grows, tick height, slope, wetness or distance from water and set from and to. Under What it places, change or add plants, objects and paint.",
            sign: Sign::You,
            place: with(Mode::PaintScatter, Tool::Biomes),
        },
        Step {
            name: "Preview and apply",
            how: "Press Preview the biomes. Blue shows what they add, and the Inspector says how much. Press Apply (Enter) to keep it or Cancel (Esc). Ctrl+Z undoes it in one step.",
            sign: Sign::Change(Part::Biomes, "Applied"),
            place: with(Mode::PaintScatter, Tool::Biomes),
        },
        Step {
            name: "Sculpt and keep it right",
            how: "With Keep biomes up to date on, sculpting or changing water runs the biomes again where the ground changed. What you painted, moved or deleted by hand stays.",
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
            how: "Press Scene in the top bar, then Select in the Tool shelf (key 2).",
            sign: Sign::Tool(Tool::Select),
            place: with(Mode::Scene, Tool::Select),
        },
        Step {
            name: "Drag a box",
            how: "Drag over the ground in the 3D view. Shift+drag adds to what is picked; Ctrl+drag takes away. What a box picks in the Inspector chooses ground, things or both.",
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
            how: "Press Paste (Ctrl+V). A ghost follows the mouse: click the ground where it goes. Match the ground there blends its edges in. You can undo this.",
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
            how: "Press Model in the top bar, then Look around (key 1). Under Add a shape in the Inspector, choose a shape (a cube suits most props) and press Add.",
            sign: Sign::Change(Part::Models, "Added"),
            place: with(Mode::Model, Tool::Look),
        },
        Step {
            name: "Edit the shape",
            how: "Press Edit shape (Tab). Pick faces with the Select tool, then use Extrude, Inset, Bevel and Loop cut in the Inspector, or the Knife tool. Each shows a preview: set the amount, then press Apply.",
            sign: Sign::Change(Part::Models, ""),
            place: with(Mode::Model, Tool::Select),
        },
        Step {
            name: "Mirror and round off",
            how: "Back in Whole models, open Modifiers and pick Mirror under Add a modifier, so you build one half only. Bevel softens the edges. Modifiers change nothing until you apply them.",
            sign: Sign::Change(Part::Models, ""),
            place: at(Mode::Model),
        },
        Step {
            name: "Give it materials",
            how: "Open Materials and press Add a material slot for each colour or texture. In Edit shape, pick faces and press Give picked faces this material.",
            sign: Sign::Change(Part::Models, ""),
            place: at(Mode::Model),
        },
        Step {
            name: "Lay out the UV map",
            how: "In Edit shape, open UV map and press Smart project, or mark seams on edges and press Unwrap. The UV map square shows the result and how much it stretches.",
            sign: Sign::Change(Part::Models, ""),
            place: at(Mode::Model),
        },
        Step {
            name: "Check it for problems",
            how: "Open Check for problems and press Check this model. It finds holes, flipped faces and doubled points, and says how to fix each one. No problems found means it is ready.",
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
            how: "Press Scene in the top bar, then Prepare models in the Tool shelf (key 3).",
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
            how: "Open Detail levels (LODs) and press Balanced. Far from the camera, the game then draws a lighter copy. You can undo this.",
            sign: Sign::Change(Part::Library, "Detail levels"),
            place: with(Mode::Scene, Tool::Prepare),
        },
        Step {
            name: "Clean up the mesh",
            how: "Open Clean up the mesh and press Merge close points. Check the preview, then press Apply. If there is nothing to fix, it says so: press Close.",
            sign: Sign::You,
            place: with(Mode::Scene, Tool::Prepare),
        },
        Step {
            name: "Place it in the world",
            how: "Press Paint and Scatter in the top bar, then Scatter objects (key 4). Click the model in the Library on the left and drag over the ground.",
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
            how: "Press Model in the top bar, pick a model, then Paint texture in the Tool shelf (key 7).",
            sign: Sign::Tool(Tool::PaintTexture),
            place: with(Mode::Model, Tool::PaintTexture),
        },
        Step {
            name: "Start painting",
            how: "Pick 1024 for the picture size, then press Start painting. A model with no UV map yet asks you to press Unwrap UVs now first.",
            sign: Sign::Change(Part::Painting, "Started painting"),
            place: with(Mode::Model, Tool::PaintTexture),
        },
        Step {
            name: "Paint on it",
            how: "Pick Soft round and hold the left mouse button over the model. Tick Left-right to paint both sides at once.",
            sign: Sign::Change(Part::Painting, "on"),
            place: with(Mode::Model, Tool::PaintTexture),
        },
        Step {
            name: "Add a smart material",
            how: "Open Layers, pick Mossy rock in the smart materials list and press Add smart material. It settles into corners and edges by itself.",
            sign: Sign::Change(Part::Painting, "smart material"),
            place: with(Mode::Model, Tool::PaintTexture),
        },
        Step {
            name: "Save the scene",
            how: "Press File > Save scene (Ctrl+S). The painting is kept in the scene, so the model looks painted in Play and in your built game.",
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
            how: "Press Materials in the top bar, then Textures at the top of the list on the left.",
            sign: Sign::When("the Textures page is open", |a| {
                a.mode == Mode::Materials && a.textures.open
            }),
            place: at(Mode::Materials),
        },
        Step {
            name: "Start from a preset",
            how: "Under Start from a preset on the left, press Stone. You can undo this.",
            sign: Sign::Change(Part::Textures, "preset"),
            place: at(Mode::Materials),
        },
        Step {
            name: "Add a box",
            how: "In the Tool shelf, press Noise. The new box is picked, so its settings are in the Inspector. Drag from a box's right dot to another's left dot to link them.",
            sign: Sign::Change(Part::Textures, "Added"),
            place: at(Mode::Materials),
        },
        Step {
            name: "Change it",
            how: "Drag a setting of the picked box in the Inspector and watch the picture change.",
            sign: Sign::Change(Part::Textures, "Changed"),
            place: at(Mode::Materials),
        },
        Step {
            name: "Use it",
            how: "Open Use it and press Make a material from this. The new material is in Materials mode, ready to put on a model or a ground layer.",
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
            how: "Press Materials in the top bar. If the texture maker shows, press Materials at the top of the list on the left.",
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
            how: "In the Tool shelf, press Colour. The new box is picked: choose its colour in the Inspector, then link it to the material's Colour dot.",
            sign: Sign::Change(Part::Materials, "Added"),
            place: at(Mode::Materials),
        },
        Step {
            name: "Use it on something",
            how: "Open Use this material on and tick an object, such as Boulder, or a ground layer.",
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
            how: "Press Characters and Rigging in the top bar. Its Rigging steps sit where this guide is, and this guide's step stays on top.",
            sign: Sign::Mode(Mode::Characters),
            place: at(Mode::Characters),
        },
        Step {
            name: "Bring in a character",
            how: "Press Practice person, or bring in your own model. Then press Next step in the Rigging steps until Pick the body type.",
            sign: Sign::Change(Part::Characters, "Brought in"),
            place: at(Mode::Characters),
        },
        Step {
            name: "Place the joint markers",
            how: "Press Place joint markers, check them, then press Place these markers. Drag any that sit wrong with Move joint markers. For extra heads, wings or legs, Add joints adds a joint where you click.",
            sign: Sign::Change(Part::Characters, "joint markers"),
            place: with(Mode::Characters, Tool::Markers),
        },
        Step {
            name: "Make the skeleton",
            how: "Press Next step, then Make skeleton and skin, then Make this skeleton.",
            sign: Sign::Change(Part::Characters, "skeleton"),
            place: at(Mode::Characters),
        },
        Step {
            name: "Try a pose",
            how: "Press Next step. Open Ready-made poses, pick Waving and press Use this pose. Pose bones lets you drag bones yourself.",
            sign: Sign::Change(Part::Characters, "Posed"),
            place: with(Mode::Characters, Tool::Pose),
        },
        Step {
            name: "Make a clip",
            how: "Press Next step, then New clip from the pose. Play shows it moving. Pick Third-person next to Play in the top bar to walk as this character.",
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
            how: "Press Animate in the top bar. The Timeline appears at the bottom with play controls and tracks.",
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
            how: "Press Play or Space. Pick Shot camera at the top of the Timeline to see what the movie shows.",
            sign: Sign::When("the Timeline plays", |a| a.tl.play.playing),
            place: at(Mode::Animate),
        },
        Step {
            name: "Change the camera",
            how: "Move the play head, fly the view where you want it, then press Key camera from this view (K). Pick a key to choose how it moves, such as Smooth start and stop.",
            sign: Sign::Change(Part::Timeline, ""),
            place: at(Mode::Animate),
        },
        Step {
            name: "Render the movie",
            how: "In the Inspector under Render out, pick a size and Video, then press Render movie. The bottom bar says where the file went.",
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
            how: "Next to Play in the top bar, pick First-person, Third-person or Free camera. Third-person plays as the scene's character, or a practice person.",
            sign: Sign::You,
            place: None,
        },
        Step {
            name: "Press Play",
            how: "Press Play or F5. Walk with W A S D and the mouse, and jump with Space. Whatever moves while you play is put back when you stop.",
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
            how: "Press Model in the top bar, then Look around (key 1). Under Add a shape, pick Ball (rings) and press Add. You can undo this.",
            sign: Sign::Change(Part::Models, "Added"),
            place: with(Mode::Model, Tool::Look),
        },
        Step {
            name: "Lift it up",
            how: "Pick Move (W) and drag the green arrow up, so the ball starts in the air. Turn, Resize, and Move, turn and resize work the same way.",
            sign: Sign::Change(Part::Models, ""),
            place: with(Mode::Model, Tool::Move),
        },
        Step {
            name: "Let physics move it",
            how: "Open Physics in the Inspector and pick Pushed by physics. Show shapes draws the shape it bumps with.",
            sign: Sign::Change(Part::Physics, "Changed physics"),
            place: at(Mode::Model),
        },
        Step {
            name: "Play it",
            how: "Press Play (F5). The ball falls and rolls down the slope. Press F5 again to stop; it goes back to where it was.",
            sign: Sign::Playing,
            place: None,
        },
    ],
};

pub const CHOOSE_PLAYER: GuideDef = GuideDef {
    id: "choose_player",
    title: "Choose your player",
    result: "A character with a skeleton that you walk as, standing where your game starts.",
    group: Group::Game,
    practice: Some(&practice::HILLS),
    steps: &[
        Step {
            name: "Pick Third-person",
            how: "Next to Play in the top bar, pick Third-person: you walk as your character, with the camera behind it. First-person and Free camera are the other ways to play.",
            sign: Sign::When("Third-person is picked", |a| {
                a.play.kind == tf_play::PlayerKind::ThirdPerson
            }),
            place: None,
        },
        Step {
            name: "Bring in a character",
            how: "Press Characters and Rigging in the top bar, then Practice person, or Open a model file... for your own. A scene has one character, and it is the player.",
            sign: Sign::Change(Part::Characters, "Brought in"),
            place: at(Mode::Characters),
        },
        Step {
            name: "Give it a skeleton",
            how: "Press Next step in the Rigging steps until Place joint markers, press it, then Place these markers. Press Next step, Make skeleton and skin, then Make this skeleton. Now its legs walk.",
            sign: Sign::Change(Part::Characters, "skeleton"),
            place: at(Mode::Characters),
        },
        Step {
            name: "Move it to the start",
            how: "Press Model in the top bar and click the character, or pick it in the In the scene list. Pick Move (W) and drag the arrows to where the game starts.",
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
            how: "Press Model in the top bar, then Look around (key 1). Under Add a shape in the Inspector, pick Cylinder and press Add. It lands on the ground in the middle of the view.",
            sign: Sign::Change(Part::Models, "Added"),
            place: with(Mode::Model, Tool::Look),
        },
        Step {
            name: "Squash it into a coin",
            how: "Pick Resize (R) and drag the green handle down until the cylinder is thin, like a coin. Pick Move (W) and lift it a little off the ground.",
            sign: Sign::Change(Part::Models, ""),
            place: with(Mode::Model, Tool::Resize),
        },
        Step {
            name: "Make it gold",
            how: "Open Materials in the Inspector, click the colour box beside Material and pick a gold yellow. The coin changes colour straight away.",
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
            how: "Type Coin in the Name box at the top of the Inspector. Logic mode lists it as Model: Coin, so you can find it to give it rules.",
            sign: Sign::When("a model is called Coin", |a| {
                a.models.doc.list.models.iter().any(|m| m.name == "Coin")
            }),
            place: at(Mode::Model),
        },
        Step {
            name: "Let the player pass through",
            how: "Open Physics and tick Trigger zone. The player walks through it instead of bumping into it, and its rules hear when something enters.",
            sign: Sign::Change(Part::Physics, ""),
            place: at(Mode::Model),
        },
    ],
};

pub const COIN_AND_SCORE: GuideDef = GuideDef {
    id: "coin_and_score",
    title: "Make the coin count",
    result: "Game rules on the coin that notice the player, play a sound, tell the scene and destroy the coin, and scene rules that add 1 to the score.",
    group: Group::Game,
    practice: Some(&practice::COIN),
    steps: &[
        Step {
            name: "Give the coin rules",
            how: "Press Logic in the top bar. Under Game rules on, pick Model: Coin, then press Add a behaviour. Rules on a model go with it, so copies of the coin get them too.",
            sign: Sign::Change(Part::Logic, "Added Rules"),
            place: at(Mode::Logic),
        },
        Step {
            name: "Notice the player",
            how: "Press Boxes on the left, then When something enters, If and Is the player. Link them: drag from a box's right dot to the next box's left dot, so only the player picks the coin up.",
            sign: Sign::Change(Part::Logic, "Added Is the player"),
            place: at(Mode::Logic),
        },
        Step {
            name: "Play the Coin sound",
            how: "Open Do and press Play a sound. Link Yes on If to it. In the Inspector, pick Coin, the sound from Make a sound. It plays where the coin is.",
            sign: Sign::Change(Part::Logic, "Added Play a sound"),
            place: at(Mode::Logic),
        },
        Step {
            name: "Tell the scene, then go",
            how: "Press Send message and name it Coin, then press Destroy. Link them after Play a sound. Destroy with nothing on its Thing dot removes this coin and frees it from memory.",
            sign: Sign::Change(Part::Logic, "Added Destroy"),
            place: at(Mode::Logic),
        },
        Step {
            name: "Count coins in the scene",
            how: "Pick The whole scene under Game rules on and press Add a behaviour. Add When a message arrives named Coin and Change variable named Score with By 1, and link them. One score for every coin.",
            sign: Sign::Change(Part::Logic, "Added Change variable"),
            place: at(Mode::Logic),
        },
        Step {
            name: "Try it",
            how: "Press Play (F5) and walk into the coin. You hear it, it goes, and the score goes up. If nothing happens, Things to fix in the Inspector names the missing link.",
            sign: Sign::Playing,
            place: None,
        },
    ],
};

pub const WIN_AND_LOSE: GuideDef = GuideDef {
    id: "win_and_lose",
    title: "Win and lose",
    result: "A You win screen at five coins, and a Time's up screen when a 60 second clock runs out.",
    group: Group::Game,
    practice: Some(&practice::COIN_GAME),
    steps: &[
        Step {
            name: "Make the win and lose screens",
            how: "In Menus and HUD, press Add a ready-made screen and pick Message, twice. Name one You win and the other Time's up in the Inspector, and click each one's text to change what it says.",
            sign: Sign::When("there are screens called You win and Time's up", |a| {
                let has = |n: &str| a.game_ui.doc.screens.iter().any(|s| s.name == n);
                has("You win") && has("Time's up")
            }),
            place: at(Mode::GameUi),
        },
        Step {
            name: "Win at 5 coins",
            how: "In Logic, open The whole scene's rules. After Change variable, add If. Add Variable named Score and Is at least with 5, link them into If, and link Yes to Show screen named You win.",
            sign: Sign::Change(Part::Logic, "Added Show screen"),
            place: at(Mode::Logic),
        },
        Step {
            name: "Start a 60 second clock",
            how: "After Set variable on the Play button, add Start timer. Name it Clock and set Seconds to 60. The clock starts when the player presses Play on the main menu.",
            sign: Sign::Change(Part::Logic, "Added Start timer"),
            place: at(Mode::Logic),
        },
        Step {
            name: "Lose when the clock ends",
            how: "Add When a timer ends named Clock, then Show screen named Time's up, and link them. A Message screen pauses the game while it is up.",
            sign: Sign::Change(Part::Logic, "Added When a timer ends"),
            place: at(Mode::Logic),
        },
        Step {
            name: "Try both",
            how: "Press Play (F5) and Play on the menu. Pick up every coin to win. Play again and wait for the clock to lose. Esc stops playing.",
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
            how: "Press Model in the top bar, pick Look around (key 1) and click the coin, or Coin in the In the scene list.",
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
            how: "Press Duplicate (Shift+D). The copy has the coin's rules, physics and colour, and Move is picked so you can place it.",
            sign: Sign::Change(Part::Models, "Duplicated"),
            place: at(Mode::Model),
        },
        Step {
            name: "Spread them out",
            how: "Drag the arrows to move the copy somewhere else. Duplicate and move again until there are five coins, some easy to find and some hidden.",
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
            how: "Press Play (F5), then Play on the menu, and walk through each coin. Each one plays its sound and goes, and the score goes up by 1.",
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
            how: "Press Logic in the top bar. Under Game rules on, pick what the rules belong to, such as The whole scene.",
            sign: Sign::Mode(Mode::Logic),
            place: at(Mode::Logic),
        },
        Step {
            name: "Add a script",
            how: "Press Add a C# script. It starts as a small script that works, so you can change it a bit at a time. You can undo this.",
            sign: Sign::Change(Part::Logic, "Added Script"),
            place: at(Mode::Logic),
        },
        Step {
            name: "Change it",
            how: "In the middle, change the words inside Show(...) to your own. Show as C# on a Logic graph shows the same rules written in C#.",
            sign: Sign::Change(Part::Logic, "Edited"),
            place: at(Mode::Logic),
        },
        Step {
            name: "Check it",
            how: "Press Check the script. The bottom bar says if there is a mistake and on which line.",
            sign: Sign::You,
            place: at(Mode::Logic),
        },
        Step {
            name: "Play it",
            how: "Press Play (F5). Your words show in the strip above the view. docs/CSHARP.md says how to get .NET if Play asks for it.",
            sign: Sign::Playing,
            place: None,
        },
    ],
};

pub const GAME_UI: GuideDef = GuideDef {
    id: "game_ui",
    title: "Make a main menu and a HUD",
    result: "A main menu that waits for Play, and a score in the corner that starts at 0, on every screen size.",
    group: Group::Game,
    practice: Some(&practice::HILLS),
    steps: &[
        Step {
            name: "Add the ready-made screens",
            how: "Press Menus and HUD in the top bar. In the list on the left, press Add a ready-made screen and pick Main menu, then do the same for HUD. You can undo each one.",
            sign: Sign::Change(Part::Screens, "Added the"),
            place: at(Mode::GameUi),
        },
        Step {
            name: "Name your game",
            how: "Open Main menu, click the title on the canvas and type your game's name under What it says in the Inspector.",
            sign: Sign::Change(Part::Screens, ""),
            place: at(Mode::GameUi),
        },
        Step {
            name: "Look at it on other screens",
            how: "Pick Phone on its side and Ultra-wide in Look at it on, above the canvas. Everything stays in its corner. Checks in the Inspector says if any text gets too small.",
            sign: Sign::You,
            place: at(Mode::GameUi),
        },
        Step {
            name: "Start the score at 0",
            how: "In Logic mode, pick The whole scene and open its rules, or press Add a behaviour. Add When a button is pressed named Play, then Set variable named Score with To 0, and link them.",
            sign: Sign::Change(Part::Logic, "Added Set variable"),
            place: at(Mode::Logic),
        },
        Step {
            name: "Play it from the menu",
            how: "Press Play (F5). The main menu shows over the waiting game: press Play on it, or use the arrow keys and Enter. The HUD's Score: {Score} shows the score. Quit stops playing.",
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
            how: "Press Scene in the top bar, then Look in the Scene list on the left.",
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
            how: "Hold Before to see the scene without the look, and let go to see it again.",
            sign: Sign::You,
            place: at(Mode::Scene),
        },
        Step {
            name: "Make it yours",
            how: "Open Bands, lines and paper and drag Outline width or Light bands.",
            sign: Sign::Change(Part::Look, "changed"),
            place: at(Mode::Scene),
        },
        Step {
            name: "See it while you play",
            how: "Press Play (F5). The game is drawn in the same style, and so is a game you build. Press F5 again to stop.",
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
            how: "Press Effects in the top bar. The middle shows the effect on a small stage.",
            sign: Sign::Mode(Mode::Effects),
            place: at(Mode::Effects),
        },
        Step {
            name: "Start from a preset",
            how: "Open Start from a preset and press Sparks. Press Apply (Enter) to use it, or Add to my effect to keep what you had too.",
            sign: Sign::Change(Part::Effect, ""),
            place: at(Mode::Effects),
        },
        Step {
            name: "Change it",
            how: "Pick an emitter in the Inspector and change how many, how fast or what colour. Press Start again to watch it from the beginning.",
            sign: Sign::Change(Part::Effect, "Changed"),
            place: at(Mode::Effects),
        },
        Step {
            name: "Save the effect",
            how: "Open Files and press Save effect... Give it a name: it is saved as a .tfx.json file, and Open effect... brings it back.",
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
            how: "Press Model in the top bar, then Look around (key 1). Press Add a sound... in the Inspector and pick a WAV, OGG, MP3 or FLAC file. You can undo it.",
            sign: Sign::Change(Part::Sound, ""),
            place: with(Mode::Model, Tool::Look),
        },
        Step {
            name: "Move it",
            how: "With the sound picked, choose the Move tool (W) and drag the arrows in the 3D view. Each drag is one undo step.",
            sign: Sign::You,
            place: with(Mode::Model, Tool::Move),
        },
        Step {
            name: "Set how far it reaches",
            how: "In the Inspector, set Full volume within and Silent beyond. The two rings in the 3D view show them. Press Play to hear it.",
            sign: Sign::You,
            place: at(Mode::Model),
        },
        Step {
            name: "Turn on weather sound",
            how: "Press Sky and Weather in the top bar and open the Sound section. Weather sound follows rain, wind, nearby water and the time of day.",
            sign: Sign::Mode(Mode::SkyWeather),
            place: at(Mode::SkyWeather),
        },
        Step {
            name: "Put a sound on the Timeline",
            how: "Press Animate, add a Sound track in the Inspector, then press Add a sound file... with the play head where it should start. Render movie puts the sound into the MP4.",
            sign: Sign::Change(Part::Timeline, ""),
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
            how: "Press Sound in the top bar, then a preset in the Inspector: Pickup suits a coin, Jump a jump. It plays straight away. You can undo it.",
            sign: Sign::Mode(Mode::Sound),
            place: at(Mode::Sound),
        },
        Step {
            name: "Change two sliders",
            how: "Drag Pitch and Fade out. The sound plays again when you let go of a slider.",
            sign: Sign::Change(Part::Sound, ""),
            place: at(Mode::Sound),
        },
        Step {
            name: "Vary it",
            how: "Press Vary for a sound that is nearly the same, or Randomise for a new one of the same kind. Ctrl+Z goes back.",
            sign: Sign::Change(Part::Sound, ""),
            place: at(Mode::Sound),
        },
        Step {
            name: "Save it to the Library",
            how: "Type a name under Save, such as Coin, and press Save to Library (or Save over the Library sound, if you made one before). Play a sound boxes find it by this name.",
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
            how: "Press Scene in the top bar, then Render images in the Tool shelf (key 4).",
            sign: Sign::Tool(Tool::RenderImages),
            place: with(Mode::Scene, Tool::RenderImages),
        },
        Step {
            name: "Pick what to picture",
            how: "Click objects in the Library on the left to highlight them, such as Pine tree and Boulder.",
            sign: Sign::You,
            place: with(Mode::Scene, Tool::RenderImages),
        },
        Step {
            name: "Choose the kind of picture",
            how: "In the Inspector, pick Item icons and tick 256 px. Draw an outline and Drop shadow help icons read at a small size.",
            sign: Sign::You,
            place: with(Mode::Scene, Tool::RenderImages),
        },
        Step {
            name: "Look before saving",
            how: "Press Preview. The pictures show in the Inspector, and nothing is saved yet.",
            sign: Sign::Said("Making a preview"),
            place: with(Mode::Scene, Tool::RenderImages),
        },
        Step {
            name: "Save them",
            how: "Press Choose... to pick a folder, then Save pictures. The bottom bar says where they went.",
            sign: Sign::Said("Saving pictures"),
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
            how: "Press File > Save scene (Ctrl+S) and give it a name. The top bar then says Saved.",
            sign: Sign::Said("Saved the scene to"),
            place: None,
        },
        Step {
            name: "Make a change",
            how: "Change anything, such as a weather preset. The top bar says Not saved, and TerraForge keeps a copy in the autosave folder every few minutes.",
            sign: Sign::When("there are changes not saved", |a| a.has_unsaved_changes()),
            place: None,
        },
        Step {
            name: "Open a scene",
            how: "Press File > Open scene... (Ctrl+O) and pick your scene. Changes you didn't save go to the autosave first, and File > Open an autosave... brings them back.",
            sign: Sign::Said("Opened"),
            place: None,
        },
        Step {
            name: "Pick up next time",
            how: "Press View > Where you left off. It shows your scene, mode and guide, with a note for next time, and opens by itself when TerraForge starts.",
            sign: Sign::When("Where you left off is open", |a| a.left_off_open),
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
            how: "Press Scene in the top bar. The File menu has every export for the whole scene.",
            sign: Sign::Mode(Mode::Scene),
            place: at(Mode::Scene),
        },
        Step {
            name: "Export the whole scene",
            how: "Press File > Export whole scene (.glb). Blender, Godot, Unreal and Unity (with glTFast) open it. The bottom bar says where it went.",
            sign: Sign::Said("Saved"),
            place: at(Mode::Scene),
        },
        Step {
            name: "Or a folder for your engine",
            how: "Press File > Export scene for Godot, Export scene for Unreal or Export scene as USD (.usda). The folder has a note on how to open it.",
            sign: Sign::Said("Saved the ground and"),
            place: at(Mode::Scene),
        },
        Step {
            name: "Unity",
            how: "Add the TerraForge companion package to your Unity project, then open TerraForge > Open TerraForge window. Its Start here page takes it from there.",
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
            how: "Press Phone next to Will this view fit on. Picking a target goes in the undo list, so Ctrl+Z picks the one before.",
            sign: Sign::When("Phone is picked", |a| {
                a.perf.budgets.picked().name == "Phone"
            }),
            place: None,
        },
        Step {
            name: "Read the lights",
            how: "Each count has a light and a word: Fine, Close or Over. Hover a count to see what it means. Move the camera: the counts follow what a game camera there would see.",
            sign: Sign::You,
            place: None,
        },
        Step {
            name: "Follow one piece of advice",
            how: "When a light says Over, the box under it names the biggest causes and what to do. For example, pick Far scenery detail levels for a model in Prepare models, and watch the light change.",
            sign: Sign::You,
            place: with(Mode::Scene, Tool::Prepare),
        },
        Step {
            name: "Change a budget",
            how: "Open Change the budgets and drag one number. The lights move with it. Ctrl+Z undoes it, and Reset to the starting numbers puts every number back.",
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
            how: "Press Logic in the top bar. Things to fix in the Inspector names any box with a missing link or name. Pick each set of rules under Game rules on and fix what it lists.",
            sign: Sign::When("the game rules have nothing to fix", |a| {
                a.mode == Mode::Logic && crate::build_game::rules_to_fix(a) == 0
            }),
            place: at(Mode::Logic),
        },
        Step {
            name: "Play it start to end",
            how: "Press Play (F5), start from the main menu and play as a player would: win once and lose once. Anything that goes wrong is listed in Notices.",
            sign: Sign::Playing,
            place: None,
        },
        Step {
            name: "Check it runs smoothly",
            how: "Press Ctrl+Shift+P for Performance. Each count says Fine, Close or Over for the computer you pick. Fix anything that says Over: the box under it says how.",
            sign: Sign::Said("Performance is open"),
            place: None,
        },
        Step {
            name: "Save the scene",
            how: "Press File > Save scene (Ctrl+S). The top bar says Saved.",
            sign: Sign::Said("Saved the scene to"),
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
            how: "Type your game's name, such as Coin hunt. Press Choose... beside Icon for a square PNG picture, or keep Terra Forge's. Pick Full screen or In a window.",
            sign: Sign::Change(Part::Build, ""),
            place: None,
        },
        Step {
            name: "Read Before you build",
            how: "Each line says Fine, Close or Over: the game rules, a screen shown at start, the sounds and scripts it needs, and how heavy the scene is. Fix anything that says Over first.",
            sign: Sign::You,
            place: None,
        },
        Step {
            name: "Press Build game",
            how: "Press Build game. It makes a folder in builds, beside your scene, with the player program and your game in it. The bottom bar says where it went and how big it is.",
            sign: Sign::Said("Built"),
            place: None,
        },
        Step {
            name: "Play the built game",
            how: "Press Play the built game. It opens like any program, at your main menu. Give the whole folder to a friend: they need nothing else to play it.",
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
            how: "Press Terrain in the top bar.",
            sign: Sign::Mode(Mode::Terrain),
            place: at(Mode::Terrain),
        },
        Step {
            name: "Export for Unity",
            how: "Open Heightmap files in the Inspector and press Export terrain for Unity, or use the File menu. The bottom bar says where the files went.",
            sign: Sign::Said("Saved the terrain to"),
            place: at(Mode::Terrain),
        },
        Step {
            name: "Bring it into Unity",
            how: "In that folder, unity-import.txt has the settings for Unity's terrain import: the size, the height and how the bytes are laid out. The TerraForge companion package in Unity reads them for you.",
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
            how: "Press Model in the top bar and pick the model to send.",
            sign: Sign::Mode(Mode::Model),
            place: at(Mode::Model),
        },
        Step {
            name: "Export it as .fbx",
            how: "Open Export in the Inspector and press Export for Unity (.fbx). Drag the file into Unity's Assets.",
            sign: Sign::Said("Saved"),
            place: at(Mode::Model),
        },
        Step {
            name: "Or send a Library model",
            how: "Press Scene in the top bar, then Prepare models in the Tool shelf (key 3), and click a model in the Library.",
            sign: Sign::Tool(Tool::Prepare),
            place: with(Mode::Scene, Tool::Prepare),
        },
        Step {
            name: "Send it to the project",
            how: "Open Send to Unity and press Pick the Unity project. Then press Check what will be written, read the list, and press Send to Unity.",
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
            how: "Press Materials in the top bar. If the texture maker shows, press Materials at the top of the list on the left.",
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
            how: "Open Export for Unity and press Export for Unity. The README in exports/unity_materials says how to set it up; it needs Unity's URP.",
            sign: Sign::You,
            place: at(Mode::Materials),
        },
        Step {
            name: "Export a texture",
            how: "Press Textures at the top of the list, open Use it and press Export for Unity. A painted model's texture set is in Model mode, under Paint texture's Save for Unity.",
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
            how: "Press Scene in the top bar, then Look in the Scene list on the left.",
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
            how: "Press File > Export look for Unity (look.json). The TerraForge package in Unity draws the same style.",
            sign: Sign::You,
            place: at(Mode::Scene),
        },
        Step {
            name: "Go to Effects",
            how: "Press Effects in the top bar and start from a preset, such as Sparks.",
            sign: Sign::Mode(Mode::Effects),
            place: at(Mode::Effects),
        },
        Step {
            name: "Export the effect",
            how: "Open Files and press Export for Unity. It writes Unity Particle Systems with their pictures and shapes. The bottom bar says where it went.",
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
            how: "Press Animate in the top bar.",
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
            how: "Open Unity in the Inspector and press Export timeline for Unity. The folder holds timeline.json and the character.",
            sign: Sign::Said("Saved"),
            place: at(Mode::Animate),
        },
        Step {
            name: "Export the character alone",
            how: "In Characters and Rigging or Animate mode, press File > Export character for Unity (.glb). It holds the model, skeleton and clips.",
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
            how: "Press Menus and HUD in the top bar. Press Add a ready-made screen and pick Main menu, or use the screens you made.",
            sign: Sign::Change(Part::Screens, "Added the"),
            place: at(Mode::GameUi),
        },
        Step {
            name: "Export them",
            how: "Press File > Export game UI for Godot and Unity. It writes every screen to exports/game_ui.",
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
pub const ALL: [&GuideDef; 40] = [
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
    &COIN_AND_SCORE,
    &GAME_UI,
    &WIN_AND_LOSE,
    &PLACE_COINS,
    &RULE_IN_CSHARP,
    &PAINTED_LOOK,
    &MAKE_AN_EFFECT,
    &SCENE_SOUND,
    &MAKE_A_SOUND,
    &RENDER_PICTURES,
    &SAVE_AND_OPEN,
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
