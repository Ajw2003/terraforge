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
    result: "A shaped terrain, saved as a heightmap that Unity can read.",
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
            name: "Export for Unity",
            how: "Open Heightmap files in the Inspector and press Export terrain for Unity, or use the File menu. The bottom bar says where the files went; unity-import.txt there has the Unity settings.",
            sign: Sign::Said("Saved the terrain to"),
            place: at(Mode::Terrain),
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
    result: "Ground shaped from a heightmap picture made in another program, ready to paint and export.",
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
            name: "Export for Unity",
            how: "Under Heightmap files, press Export terrain for Unity. The bottom bar says where the files went.",
            sign: Sign::Said("Saved the terrain to"),
            place: at(Mode::Terrain),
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
    result: "A low-poly model with a UV map and materials, saved as an .fbx file that Unity opens on its own.",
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
            name: "Check and export",
            how: "Open Check for problems, press Check this model and fix what it finds. Then open Export and press Export for Unity (.fbx). Drag the file into Unity's Assets.",
            sign: Sign::Said("Saved"),
            place: at(Mode::Model),
        },
    ],
};

pub const GAME_READY: GuideDef = GuideDef {
    id: "game_ready",
    title: "Get your own model game-ready",
    result: "A Library model with detail levels and a clean mesh, sent to your Unity project.",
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
            name: "Send it to Unity",
            how: "Open Send to Unity and press Pick the Unity project. Then press Check what will be written, read the list, and press Send to Unity.",
            sign: Sign::You,
            place: with(Mode::Scene, Tool::Prepare),
        },
    ],
};

pub const PAINT_A_TEXTURE: GuideDef = GuideDef {
    id: "paint_a_texture",
    title: "Paint a texture on a model",
    result: "A model painted by hand, with a smart material layer, saved as a texture set for Unity.",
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
            name: "Save it for Unity",
            how: "Open Save for Unity and press Save texture set for Unity. The bottom bar says where the pictures went.",
            sign: Sign::You,
            place: with(Mode::Model, Tool::PaintTexture),
        },
    ],
};

pub const TEXTURE_FROM_BOXES: GuideDef = GuideDef {
    id: "texture_from_boxes",
    title: "Make a texture from boxes",
    result: "A seamless texture built from linked boxes, turned into a material or exported for Unity.",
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
            how: "Open Use it and press Make a material from this. Export for Unity there saves the pictures instead.",
            sign: Sign::Change(Part::Materials, "from a texture"),
            place: at(Mode::Materials),
        },
    ],
};

pub const MAKE_A_MATERIAL: GuideDef = GuideDef {
    id: "make_a_material",
    title: "Make a material",
    result: "A material of your own, used on a Library object or a ground layer, and saved for Unity.",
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
        Step {
            name: "Save it for Unity",
            how: "Press Export for Unity. The bottom bar says where it went.",
            sign: Sign::You,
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
            how: "Press Next step, then New clip from the pose. Play shows it moving. Export character for Unity in the File menu saves it.",
            sign: Sign::Change(Part::Characters, "clip"),
            place: at(Mode::Characters),
        },
    ],
};

pub const SHORT_SHOT: GuideDef = GuideDef {
    id: "short_shot",
    title: "Make a short shot",
    result: "A video of the shot, and a timeline file Unity can rebuild as a Timeline.",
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
        Step {
            name: "Export for Unity",
            how: "Open Unity in the Inspector and press Export timeline for Unity. The folder holds timeline.json and the character.",
            sign: Sign::Said("Saved"),
            place: at(Mode::Animate),
        },
    ],
};

// ---- Play and game rules --------------------------------------------------------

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

pub const COIN_AND_SCORE: GuideDef = GuideDef {
    id: "coin_and_score",
    title: "Make a coin that adds to a score",
    result: "A coin the player can walk through, with game rules that add 1 to a Score each time.",
    group: Group::Game,
    practice: Some(&practice::HILLS),
    steps: &[
        Step {
            name: "Make the coin",
            how: "In Model mode with Look around picked, add a Cylinder. Open Physics and tick Trigger zone, so the player passes through it and the rules hear about it.",
            sign: Sign::Change(Part::Physics, ""),
            place: with(Mode::Model, Tool::Look),
        },
        Step {
            name: "Give it game rules",
            how: "Press Logic in the top bar. Under Game rules on, pick Model: Cylinder, then press Add a behaviour. You can undo this.",
            sign: Sign::Change(Part::Logic, "Added Rules"),
            place: at(Mode::Logic),
        },
        Step {
            name: "Notice the player",
            how: "On the left, press When something enters, then If and Is the player. Link them: drag from a box's right dot to the next box's left dot.",
            sign: Sign::Change(Part::Logic, "Added When something enters"),
            place: at(Mode::Logic),
        },
        Step {
            name: "Add to the score",
            how: "Open Variables and press Change variable. In the Inspector, name it Score and set By to 1. Link it to Yes on If.",
            sign: Sign::Change(Part::Logic, "Added Change variable"),
            place: at(Mode::Logic),
        },
        Step {
            name: "Try it",
            how: "Press Play (F5) and walk into the coin. If nothing happens, Things to fix in the Inspector names the missing link.",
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
    result: "A main menu that waits for Play, and a score in the corner that a Logic graph keeps up to date, on every screen size.",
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
            name: "Keep the score",
            how: "In Logic mode, add When play starts, then Set variable named Score. Add a When a button is pressed box named Play to start your game's rules if you like. The HUD's Score: {Score} shows it.",
            sign: Sign::Change(Part::Logic, "Set variable"),
            place: at(Mode::Logic),
        },
        Step {
            name: "Play it",
            how: "Press Play (F5). The main menu shows over the waiting game: press Play on it, or use the arrow keys and Enter. Quit stops playing.",
            sign: Sign::Playing,
            place: None,
        },
        Step {
            name: "Export it",
            how: "File > Export game UI for Godot and Unity writes Godot scenes and the files the Unity companion builds a Canvas from, in exports/game_ui.",
            sign: Sign::Said("Exported"),
            place: at(Mode::GameUi),
        },
    ],
};

// ---- Looks, effects, sound and pictures -----------------------------------------

pub const PAINTED_LOOK: GuideDef = GuideDef {
    id: "painted_look",
    title: "Give the scene a painted look",
    result: "The whole scene drawn in a style such as ink on paper or soft toon, saved for Unity.",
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
            name: "Save it for Unity",
            how: "Press File > Export look for Unity (look.json). The bottom bar says where it went.",
            sign: Sign::You,
            place: at(Mode::Scene),
        },
    ],
};

pub const MAKE_AN_EFFECT: GuideDef = GuideDef {
    id: "make_an_effect",
    title: "Make an effect",
    result: "A particle effect such as sparks or smoke, changed to suit you and saved for Unity.",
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
            name: "Save it for Unity",
            how: "Open Files and press Export for Unity. The bottom bar says where it went.",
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
    result: "A short game sound saved as a WAV file in the Library, ready for a placed sound or the Timeline.",
    group: Group::Pictures,
    practice: None,
    steps: &[
        Step {
            name: "Pick a preset",
            how: "Press Sound in the top bar, then a preset such as Jump or Pickup in the Inspector. It plays straight away. You can undo it.",
            sign: Sign::Change(Part::Sound, ""),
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
            how: "Type a name under Save and press Save to Library. It is listed in the Library on the left.",
            sign: Sign::Said("Saved"),
            place: at(Mode::Sound),
        },
        Step {
            name: "Use it in the scene",
            how: "In Model mode, press Add a Library sound in the Inspector, or add it to a Sound track in Animate mode.",
            sign: Sign::You,
            place: at(Mode::Model),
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

// ---- Files and game engines -------------------------------------------------------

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
    group: Group::Files,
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
            how: "Press Ctrl+Shift+P, Help > Performance or the small light next to Notices in the bottom bar. It opens as a tab beside Guide at the top of the right column. Press Guide to see these steps again.",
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

/// Every guide, in the order the Help > Guides list shows them within a group.
pub const ALL: [&GuideDef; 28] = [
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
    &COIN_AND_SCORE,
    &RULE_IN_CSHARP,
    &GAME_UI,
    &PAINTED_LOOK,
    &MAKE_AN_EFFECT,
    &SCENE_SOUND,
    &MAKE_A_SOUND,
    &RENDER_PICTURES,
    &SAVE_AND_OPEN,
    &SEND_TO_ENGINE,
    &CHECK_PERFORMANCE,
];
