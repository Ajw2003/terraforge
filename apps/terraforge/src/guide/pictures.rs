//! A picture on every guide step, drawn under its words in the Guide
//! column: the whole Terra Forge window (guide/screen.rs) with a gold ring
//! and number on each thing to do, and a close-up of it, with the mouse.
//!
//! Pictures are drawn from a short description on each step, never shipped
//! as picture files, so a picture can't go out of date with the layout: a
//! button in a picture is drawn with the name the step's words use, and
//! `guide/tests.rs` checks every name is in those words.

use super::{GuideDef, Sign, Step};
use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, Shape, Stroke, StrokeKind, Vec2};

/// A part of the Terra Forge window, where a picture puts its rings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Area {
    /// The modes, File and the other menus, and Play.
    TopBar,
    /// The Tool shelf, down the left edge.
    Tools,
    /// The Library or Scene list (Logic's lists), the top of the left column.
    Library,
    /// The 3D view, or a mode's canvas, in the middle.
    View,
    /// The Inspector, the right column beside the Guide column.
    Inspector,
    /// The help panel at the foot of the left column: Build, Performance,
    /// the Rigging steps. (Named for where it used to be.)
    Right,
    /// The bottom: the bottom bar and the Timeline.
    Bottom,
}

/// One thing to do, drawn in the close-up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Do {
    /// Press a button with this name.
    Press(&'static str),
    /// A menu and the item in it: File > Save scene.
    Menu(&'static str, &'static str),
    /// Pick this tool in the Tool shelf.
    Tool(&'static str),
    /// Tick this box.
    Tick(&'static str),
    /// Type in a box: what the box is, and what to type.
    Type(&'static str, &'static str),
    /// Open this closed section.
    Open(&'static str),
    /// Pick from a list: what the list is, and what to pick.
    Choose(&'static str, &'static str),
    /// Drag this slider.
    Slider(&'static str),
    /// Pick a colour in this colour box.
    Colour(&'static str),
    /// Keys, such as "W A S D" or "Ctrl+S".
    Keys(&'static str),
    /// Read this, nothing to press.
    Look(&'static str),
    /// Change these words in code.
    Code(&'static str),
    /// Hold the left mouse button and drag over the ground.
    Stroke,
    /// Click a place in the 3D view.
    Click,
    /// Click points one after another.
    Points,
    /// Drag a box over the ground.
    DragBox,
    /// Drag a handle's arrow.
    Gizmo,
    /// Drag from a named dot on one Logic box to a named dot on another:
    /// (box, its dot, other box, its dot), as "Then on If to Go on Show
    /// screen" in the words.
    Wire(&'static str, &'static str, &'static str, &'static str),
}

impl Do {
    /// The words this shows that a step must use too, so the picture and
    /// the words name the same controls.
    pub fn names(self) -> Vec<&'static str> {
        match self {
            Do::Press(n)
            | Do::Tool(n)
            | Do::Tick(n)
            | Do::Open(n)
            | Do::Slider(n)
            | Do::Colour(n)
            | Do::Keys(n)
            | Do::Look(n)
            | Do::Code(n)
            | Do::Type(n, _) => vec![n],
            Do::Menu(a, b) | Do::Choose(a, b) => vec![a, b],
            Do::Wire(a, b, c, d) => vec![a, b, c, d],
            Do::Stroke | Do::Click | Do::Points | Do::DragBox | Do::Gizmo => {
                vec![]
            }
        }
    }

    /// Ground, handles and boxes take two rows.
    pub(super) fn rows(self) -> f32 {
        match self {
            Do::Stroke | Do::Click | Do::Points | Do::DragBox | Do::Gizmo | Do::Wire(..) => 2.0,
            Do::Menu(..) => 1.6,
            Do::Choose(..) => 1.4,
            _ => 1.0,
        }
    }
}

/// A step's picture: where to look, and up to three things to do there.
pub struct Pic {
    pub areas: &'static [Area],
    pub does: &'static [Do],
}

macro_rules! p {
    ($areas:expr, $does:expr $(,)?) => {
        Pic {
            areas: $areas,
            does: $does,
        }
    };
}

use Area::*;
use Do::*;

/// Every built-in guide's pictures, one for each step, in order.
pub fn pictures(id: &str) -> Option<&'static [Pic]> {
    Some(match id {
        "new_terrain" => &[
            p!(&[TopBar, View], &[Press("Terrain"), Keys("W A S D")]),
            p!(
                &[Inspector, View],
                &[Press("New hilly terrain"), Press("Apply")]
            ),
            p!(
                &[Tools, Inspector, View],
                &[Tool("Sculpt ground"), Press("Raise"), Stroke]
            ),
            p!(
                &[TopBar],
                &[Menu("File", "Save scene"), Type("name", "Coin hunt")]
            ),
        ],
        "paint_ground" => &[
            p!(
                &[TopBar, Tools],
                &[Press("Paint and Scatter"), Tool("Paint ground")]
            ),
            p!(&[Inspector, View], &[Press("Dirt"), Stroke]),
            p!(
                &[Inspector],
                &[Open("New layer"), Type("name", "Moss"), Press("Add layer")]
            ),
            p!(
                &[Inspector],
                &[Open("Chosen layer"), Choose("Looks like", "Stone")]
            ),
            p!(
                &[Inspector, View],
                &[
                    Open("Whole terrain"),
                    Press("Auto paint by slope"),
                    Press("Apply")
                ]
            ),
        ],
        "bring_in_heightmap" => &[
            p!(&[TopBar], &[Press("Terrain")]),
            p!(
                &[Inspector],
                &[Open("Heightmap files"), Slider("Height of white (m)")]
            ),
            p!(
                &[Inspector, View],
                &[Press("Import heightmap (.raw or .png)"), Press("Apply")]
            ),
            p!(&[View], &[Look("1025 x 1025")]),
            p!(&[TopBar], &[Press("Play"), Keys("W A S D")]),
        ],
        "lake_and_river" => &[
            p!(&[TopBar, Tools], &[Press("Terrain"), Tool("Add a lake")]),
            p!(&[View], &[Click, Press("Apply")]),
            p!(
                &[Tools, View],
                &[Tool("Draw a river"), Points, Press("Apply")]
            ),
            p!(
                &[Library, Inspector],
                &[Press("Lake 1"), Press("Clear pond")]
            ),
            p!(&[Tools, View], &[Tool("Test ripples"), Click]),
        ],
        "sky_and_weather" => &[
            p!(&[TopBar], &[Press("Sky and Weather")]),
            p!(&[Inspector], &[Press("Light rain")]),
            p!(&[Inspector], &[Slider("Time of day"), Press("Sunset")]),
            p!(&[Inspector], &[Open("Wind"), Slider("Wind strength")]),
        ],
        "plant_a_forest" => &[
            p!(
                &[TopBar, Tools],
                &[Press("Paint and Scatter"), Tool("Paint plants")]
            ),
            p!(&[Inspector, View], &[Press("Pine forest"), Stroke]),
            p!(
                &[Tools, Library, View],
                &[Tool("Scatter objects"), Press("Pine tree"), Stroke]
            ),
            p!(&[Tools, View], &[Tool("Erase objects"), Stroke]),
        ],
        "biomes" => &[
            p!(
                &[TopBar, Tools],
                &[Press("Paint and Scatter"), Tool("Biomes")]
            ),
            p!(
                &[Inspector],
                &[Press("Add Meadow valley"), Press("Add Lake shore")]
            ),
            p!(
                &[Inspector],
                &[Open("Where Meadow valley grows"), Tick("Slope")]
            ),
            p!(
                &[Inspector, View],
                &[Press("Preview the biomes"), Press("Apply")]
            ),
            p!(
                &[Inspector, View],
                &[Tick("Keep biomes up to date"), Stroke]
            ),
        ],
        "copy_the_world" => &[
            p!(&[TopBar, Tools], &[Press("Scene"), Tool("Select")]),
            p!(&[View], &[DragBox]),
            p!(&[Inspector], &[Press("Copy"), Keys("Ctrl+C")]),
            p!(&[Inspector, View], &[Press("Paste"), Click]),
        ],
        "game_prop" => &[
            p!(
                &[TopBar, Tools, Inspector],
                &[
                    Tool("Look around"),
                    Choose("Add a shape", "Cube"),
                    Press("Add")
                ]
            ),
            p!(
                &[Inspector, Tools, View],
                &[Press("Edit shape"), Tool("Select"), Press("Extrude")]
            ),
            p!(
                &[Inspector],
                &[
                    Press("Whole models"),
                    Open("Modifiers"),
                    Choose("Add a modifier...", "Mirror")
                ]
            ),
            p!(
                &[Inspector, View],
                &[
                    Press("Add a material slot"),
                    Choose("the list", "Material 2"),
                    Press("Give picked faces this material")
                ]
            ),
            p!(&[Inspector], &[Open("UV map"), Press("Smart project")]),
            p!(
                &[Inspector],
                &[Open("Check for problems"), Press("Check this model")]
            ),
        ],
        "game_ready" => &[
            p!(&[TopBar, Tools], &[Press("Scene"), Tool("Prepare models")]),
            p!(&[Library], &[Press("Boulder")]),
            p!(
                &[Inspector],
                &[Open("Detail levels (LODs)"), Press("Far scenery")]
            ),
            p!(
                &[Inspector],
                &[
                    Open("Clean up the mesh"),
                    Press("Merge close points"),
                    Press("Apply")
                ]
            ),
            p!(
                &[TopBar, Tools, Library, View],
                &[Tool("Scatter objects"), Stroke]
            ),
        ],
        "paint_a_texture" => &[
            p!(
                &[TopBar, Library, Tools],
                &[Press("Model"), Tool("Paint texture")]
            ),
            p!(
                &[Inspector],
                &[Choose("picture size", "1024"), Press("Start painting")]
            ),
            p!(
                &[Inspector, View],
                &[Press("Soft round"), Stroke, Tick("Left-right")]
            ),
            p!(
                &[Inspector],
                &[
                    Open("Layers"),
                    Press("Mossy rock"),
                    Press("Add smart material")
                ]
            ),
            p!(&[TopBar], &[Menu("File", "Save scene")]),
        ],
        "texture_from_boxes" => &[
            p!(&[TopBar, View], &[Press("Materials"), Press("Textures")]),
            p!(&[Library], &[Press("Stone")]),
            p!(&[Tools, View], &[Press("Noise")]),
            p!(&[Inspector], &[Slider("Detail")]),
            p!(
                &[Inspector],
                &[Open("Use it"), Press("Make a material from this")]
            ),
        ],
        "make_a_material" => &[
            p!(&[TopBar, View], &[Press("Materials")]),
            p!(&[Library], &[Press("New material")]),
            p!(&[View, Inspector], &[Click, Colour("Colour")]),
            p!(
                &[Inspector],
                &[Open("Use this material on"), Tick("Boulder")]
            ),
        ],
        "rig_a_character" => &[
            p!(&[TopBar], &[Press("Characters and Rigging")]),
            p!(
                &[Inspector, Right],
                &[Press("Practice person"), Press("Next step")]
            ),
            p!(
                &[Inspector, Tools],
                &[Press("Place joint markers"), Tool("Move joint markers")]
            ),
            p!(
                &[Right, Inspector],
                &[
                    Press("Next step"),
                    Press("Make skeleton and skin"),
                    Press("Make this skeleton")
                ]
            ),
            p!(
                &[Right, Inspector],
                &[Press("Next step"), Press("Waving"), Press("Use this pose")]
            ),
            p!(
                &[Right, Inspector, TopBar],
                &[
                    Press("Next step"),
                    Press("New clip from the pose"),
                    Choose("next to Play", "Third-person")
                ]
            ),
        ],
        "short_shot" => &[
            p!(&[TopBar, Bottom], &[Press("Animate")]),
            p!(&[Inspector], &[Press("Slow push in")]),
            p!(
                &[Bottom],
                &[Press("Play"), Keys("Space"), Press("Shot camera")]
            ),
            p!(
                &[Bottom, Inspector],
                &[Press("Key camera from this view"), Keys("K")]
            ),
            p!(&[Inspector], &[Open("Render out"), Press("Render movie")]),
        ],
        "walk_around" => &[
            p!(&[TopBar], &[Choose("Next to Play", "Third-person")]),
            p!(&[TopBar], &[Press("Play"), Keys("W A S D")]),
            p!(&[TopBar], &[Press("Stop"), Keys("Esc")]),
        ],
        "phone_ready" => &[
            p!(&[TopBar], &[Menu("File", "New scene")]),
            p!(&[TopBar, Tools], &[Press("Terrain"), Tool("Look around")]),
            p!(
                &[Inspector, View],
                &[Press("New flat terrain"), Press("Apply")]
            ),
            p!(&[TopBar], &[Choose("Next to Play", "Free camera")]),
            p!(
                &[TopBar, Library],
                &[
                    Press("Logic"),
                    Choose("Game rules on", "The player"),
                    Press("Delete")
                ]
            ),
            p!(
                &[TopBar, Inspector],
                &[
                    Menu("Window", "Phones"),
                    Press("Add a pretend phone"),
                    Press("Inspector")
                ]
            ),
        ],
        "phone_marble" => &[
            p!(
                &[Inspector],
                &[
                    Choose("Add a shape", "Ball (rings)"),
                    Press("Add"),
                    Type("Name", "Marble")
                ]
            ),
            p!(&[Inspector], &[Open("Physics"), Press("Pushed by physics")]),
            p!(
                &[Library],
                &[
                    Press("Logic list"),
                    Choose("Game rules on", "Model: Marble"),
                    Press("Add a behaviour")
                ]
            ),
            p!(&[Library, View], &[Press("Boxes"), Press("Every step")]),
            p!(
                &[Library, View],
                &[Type("Search boxes", "add force"), Press("Add force")]
            ),
            p!(
                &[Library, View],
                &[Type("Search boxes", "phone tilt"), Press("Phone tilt")]
            ),
            p!(
                &[View],
                &[
                    Wire("Every step", "Then", "Add force", "Go"),
                    Wire("Phone tilt", "Move", "Add force", "Force")
                ]
            ),
            p!(
                &[View, Inspector],
                &[Press("Add force"), Choose("Mode", "VelocityChange")]
            ),
        ],
        "phone_marble_goal" => &[
            p!(
                &[Inspector],
                &[
                    Choose("Add a shape", "Cylinder"),
                    Press("Add"),
                    Type("Name", "Goal")
                ]
            ),
            p!(
                &[Inspector],
                &[
                    Open("Place, turn and size"),
                    Type("Size", "2"),
                    Type("z", "2")
                ]
            ),
            p!(&[Tools, View], &[Tool("Move"), Gizmo]),
            p!(&[Inspector], &[Open("Physics"), Tick("Trigger zone")]),
            p!(
                &[Library],
                &[
                    Press("Logic list"),
                    Choose("Game rules on", "Model: Goal"),
                    Press("Add a behaviour")
                ]
            ),
            p!(
                &[Library, View],
                &[
                    Press("When something enters"),
                    Type("Search boxes", "show text"),
                    Press("Show text")
                ]
            ),
            p!(
                &[View],
                &[Wire("When something enters", "Then", "Show text", "Go")]
            ),
            p!(
                &[View, Inspector],
                &[Press("Show text"), Type("Text", "You win!")]
            ),
        ],
        "phone_marble_wall" => &[
            p!(
                &[TopBar, Inspector],
                &[Press("Play"), Press("Phones"), Slider("Lean right")]
            ),
            p!(
                &[Inspector],
                &[
                    Choose("Add a shape", "Cube"),
                    Press("Add"),
                    Type("Name", "Wall")
                ]
            ),
            p!(
                &[Inspector],
                &[
                    Open("Place, turn and size"),
                    Type("Size", "4"),
                    Type("z", "0.3")
                ]
            ),
            p!(&[Tools, View], &[Tool("Move"), Gizmo]),
            p!(
                &[Library],
                &[Press("Logic list"), Choose("Game rules on", "Model: Goal")]
            ),
            p!(
                &[Library, View],
                &[Type("Search boxes", "buzz phone"), Press("Buzz phone")]
            ),
            p!(&[View], &[Wire("Show text", "Then", "Buzz phone", "Go")]),
            p!(
                &[TopBar, Inspector],
                &[Press("Play"), Press("Phones"), Slider("Lean right")]
            ),
        ],
        "phone_safe" => &[
            p!(
                &[Inspector],
                &[
                    Choose("Add a shape", "Cube"),
                    Press("Add"),
                    Type("Name", "Needle")
                ]
            ),
            p!(
                &[Inspector],
                &[
                    Open("Place, turn and size"),
                    Type("Size", "3"),
                    Type("y", "0.2")
                ]
            ),
            p!(&[Tools, View], &[Tool("Move"), Gizmo]),
            p!(
                &[Library],
                &[
                    Press("Logic list"),
                    Choose("Game rules on", "Model: Needle"),
                    Press("Add a behaviour")
                ]
            ),
            p!(&[Library, View], &[Press("Boxes"), Press("Every step")]),
            p!(
                &[Library, View],
                &[Type("Search boxes", "set rotation"), Press("Set rotation")]
            ),
            p!(
                &[Library, View],
                &[
                    Type("Search boxes", "rotation from angles"),
                    Press("Rotation from angles")
                ]
            ),
            p!(
                &[View],
                &[
                    Wire("Every step", "Then", "Set rotation", "Go"),
                    Wire("Rotation from angles", "Rotation", "Set rotation", "To")
                ]
            ),
        ],
        "phone_safe_twist" => &[
            p!(
                &[Library],
                &[
                    Press("Logic list"),
                    Choose("Game rules on", "Model: Needle")
                ]
            ),
            p!(
                &[Library, View],
                &[
                    Press("Boxes"),
                    Type("Search boxes", "phone twist"),
                    Press("Phone twist")
                ]
            ),
            p!(
                &[Library, View],
                &[Type("Search boxes", "times"), Press("Times")]
            ),
            p!(
                &[View],
                &[
                    Wire("Phone twist", "Twist", "Times", "A"),
                    Wire("Times", "Result", "Rotation from angles", "Y")
                ]
            ),
            p!(&[View, Inspector], &[Press("Times"), Type("B", "-90")]),
            p!(
                &[TopBar, Inspector],
                &[Press("Play"), Press("Phones"), Slider("Lean right")]
            ),
        ],
        "phone_safe_door" => &[
            p!(
                &[Inspector],
                &[
                    Choose("Add a shape", "Cube"),
                    Press("Add"),
                    Type("Name", "Door")
                ]
            ),
            p!(
                &[Inspector],
                &[
                    Open("Place, turn and size"),
                    Type("Size", "2"),
                    Type("y", "3")
                ]
            ),
            p!(&[Tools, View], &[Tool("Move"), Gizmo]),
            p!(
                &[Library],
                &[
                    Press("Logic list"),
                    Choose("Game rules on", "Model: Door"),
                    Press("Add a behaviour")
                ]
            ),
            p!(
                &[Library, View],
                &[
                    Press("Boxes"),
                    Type("Search boxes", "phone button"),
                    Press("When a phone button is pressed")
                ]
            ),
            p!(&[Library, View], &[Type("Search boxes", "if"), Press("If")]),
            p!(
                &[Library, View],
                &[Type("Search boxes", "hide"), Press("Hide")]
            ),
            p!(
                &[Library, View],
                &[Type("Search boxes", "buzz phone"), Press("Buzz phone")]
            ),
        ],
        "phone_safe_open" => &[
            p!(
                &[Library, View],
                &[
                    Press("Logic list"),
                    Choose("Game rules on", "Model: Door"),
                    Press("Tidy up")
                ]
            ),
            p!(
                &[View],
                &[
                    Wire("When a phone button is pressed", "Then", "If", "Go"),
                    Wire("If", "Yes", "Hide", "Go"),
                    Wire("If", "No", "Buzz phone", "Go")
                ]
            ),
            p!(
                &[Library, View],
                &[
                    Press("Boxes"),
                    Type("Search boxes", "phone twist"),
                    Press("Phone twist")
                ]
            ),
            p!(
                &[Library, View],
                &[Type("Search boxes", "take away"), Press("Take away")]
            ),
            p!(
                &[Library, View],
                &[Type("Search boxes", "abs"), Press("Abs")]
            ),
            p!(
                &[Library, View],
                &[Type("Search boxes", "is less than"), Press("Is less than")]
            ),
            p!(
                &[View],
                &[
                    Wire("Phone twist", "Twist", "Take away", "A"),
                    Wire("Take away", "Left", "Abs", "A")
                ]
            ),
            p!(
                &[View],
                &[
                    Press("Tidy up"),
                    Wire("Abs", "Result", "Is less than", "A"),
                    Wire("Is less than", "Result", "If", "Is it so")
                ]
            ),
        ],
        "phone_safe_spot" => &[
            p!(
                &[Library],
                &[Press("Logic list"), Choose("Game rules on", "Model: Door")]
            ),
            p!(&[View, Inspector], &[Press("Take away"), Type("B", "0.5")]),
            p!(
                &[View, Inspector],
                &[Press("Is less than"), Type("B", "0.15")]
            ),
            p!(
                &[TopBar, Inspector],
                &[Press("Play"), Press("Phones"), Slider("Lean right")]
            ),
            p!(&[Inspector], &[Press("Hold A")]),
        ],
        "phone_bell" => &[
            p!(
                &[Inspector],
                &[
                    Choose("Add a shape", "Ball (rings)"),
                    Press("Add"),
                    Type("Name", "Puck")
                ]
            ),
            p!(&[Inspector], &[Open("Physics"), Press("Pushed by physics")]),
            p!(&[Tools, View], &[Tool("Move"), Gizmo]),
            p!(
                &[Library],
                &[
                    Press("Logic list"),
                    Choose("Game rules on", "Model: Puck"),
                    Press("Add a behaviour")
                ]
            ),
            p!(
                &[Library, View],
                &[
                    Press("Boxes"),
                    Type("Search boxes", "swung"),
                    Press("When a phone is swung")
                ]
            ),
            p!(
                &[Library, View],
                &[Type("Search boxes", "add force"), Press("Add force")]
            ),
            p!(
                &[View],
                &[Wire("When a phone is swung", "Then", "Add force", "Go")]
            ),
            p!(
                &[View, Inspector],
                &[Press("Add force"), Choose("Mode", "VelocityChange")]
            ),
        ],
        "phone_bell_strength" => &[
            p!(
                &[Library],
                &[Press("Logic list"), Choose("Game rules on", "Model: Puck")]
            ),
            p!(
                &[Library, View],
                &[
                    Press("Boxes"),
                    Type("Search boxes", "times"),
                    Press("Times")
                ]
            ),
            p!(
                &[Library, View],
                &[Type("Search boxes", "position"), Press("Position")]
            ),
            p!(
                &[View],
                &[
                    Press("Tidy up"),
                    Wire("When a phone is swung", "Strength", "Times", "A"),
                    Wire("Times", "Result", "Position", "Y")
                ]
            ),
            p!(
                &[View],
                &[Wire("Position", "Position", "Add force", "Force")]
            ),
            p!(&[View, Inspector], &[Press("Times"), Type("B", "20")]),
            p!(
                &[TopBar, Inspector],
                &[Press("Play"), Press("Phones"), Press("Swing")]
            ),
        ],
        "phone_bell_ring" => &[
            p!(
                &[Inspector],
                &[
                    Choose("Add a shape", "Cylinder"),
                    Press("Add"),
                    Type("Name", "Bell")
                ]
            ),
            p!(&[Tools, View], &[Tool("Move"), Gizmo]),
            p!(&[Inspector], &[Open("Physics"), Tick("Trigger zone")]),
            p!(
                &[Library],
                &[
                    Press("Logic list"),
                    Choose("Game rules on", "Model: Bell"),
                    Press("Add a behaviour")
                ]
            ),
            p!(
                &[Library, View],
                &[
                    Press("When something enters"),
                    Type("Search boxes", "show text"),
                    Press("Show text")
                ]
            ),
            p!(
                &[View],
                &[Wire("When something enters", "Then", "Show text", "Go")]
            ),
            p!(
                &[View, Inspector],
                &[Press("Show text"), Type("Text", "Ding!")]
            ),
            p!(
                &[TopBar, Inspector],
                &[Press("Play"), Press("Phones"), Press("Swing")]
            ),
        ],
        "phone_aim" => &[
            p!(
                &[Inspector],
                &[
                    Choose("Add a shape", "Cube"),
                    Press("Add"),
                    Type("Name", "Board")
                ]
            ),
            p!(
                &[Inspector],
                &[
                    Open("Place, turn and size"),
                    Type("Size", "10"),
                    Type("y", "6")
                ]
            ),
            p!(&[Inspector], &[Type("z", "0.3")]),
            p!(&[Tools, View], &[Tool("Move"), Gizmo, Keys("F")]),
            p!(
                &[Inspector],
                &[
                    Choose("Add a shape", "Ball (rings)"),
                    Press("Add"),
                    Type("Name", "Aim")
                ]
            ),
            p!(
                &[Inspector],
                &[Type("x", "0.4"), Type("y", "0.4"), Type("z", "0.4")]
            ),
            p!(&[Inspector], &[Open("Physics"), Press("Moved by logic")]),
            p!(
                &[Library],
                &[
                    Press("Logic list"),
                    Choose("Game rules on", "Model: Aim"),
                    Press("Add a behaviour")
                ]
            ),
        ],
        "phone_aim_board" => &[
            p!(
                &[Library],
                &[Press("Logic list"), Choose("Game rules on", "Model: Aim")]
            ),
            p!(&[Library, View], &[Press("Boxes"), Press("Every step")]),
            p!(
                &[Library, View],
                &[Type("Search boxes", "set position"), Press("Set position")]
            ),
            p!(
                &[Library, View],
                &[Type("Search boxes", "find by name"), Press("Find by name")]
            ),
            p!(
                &[Library, View],
                &[Type("Search boxes", "position of"), Press("Position of")]
            ),
            p!(
                &[Library, View],
                &[Type("Search boxes", "add"), Press("Add")]
            ),
            p!(
                &[View],
                &[
                    Press("Tidy up"),
                    Wire("Every step", "Then", "Set position", "Go"),
                    Wire("Find by name", "Thing", "Position of", "Thing")
                ]
            ),
            p!(
                &[View],
                &[
                    Wire("Position of", "Position", "Add", "A"),
                    Wire("Add", "Sum", "Set position", "To")
                ]
            ),
        ],
        "phone_aim_across" => &[
            p!(
                &[Library, View],
                &[
                    Press("Logic list"),
                    Choose("Game rules on", "Model: Aim"),
                    Press("Tidy up")
                ]
            ),
            p!(
                &[View, Inspector],
                &[Press("Find by name"), Choose("Object", "Board")]
            ),
            p!(
                &[Library, View],
                &[
                    Press("Boxes"),
                    Type("Search boxes", "phone pointer"),
                    Press("Phone pointer")
                ]
            ),
            p!(
                &[Library, View],
                &[Type("Search boxes", "lerp"), Press("Lerp")]
            ),
            p!(
                &[Library, View],
                &[Type("Search boxes", "position"), Press("Position")]
            ),
            p!(
                &[View],
                &[
                    Press("Tidy up"),
                    Wire("Phone pointer", "X", "Lerp", "T"),
                    Wire("Lerp", "Result", "Position", "X")
                ]
            ),
            p!(&[View], &[Wire("Position", "Position", "Add", "B")]),
            p!(
                &[View, Inspector],
                &[Press("Lerp"), Type("A", "-4"), Type("B", "4")]
            ),
        ],
        "phone_aim_up" => &[
            p!(
                &[Library, View],
                &[
                    Press("Logic list"),
                    Choose("Game rules on", "Model: Aim"),
                    Press("Tidy up")
                ]
            ),
            p!(
                &[Library, View],
                &[Press("Boxes"), Type("Search boxes", "lerp"), Press("Lerp")]
            ),
            p!(
                &[View],
                &[
                    Press("Tidy up"),
                    Wire("Phone pointer", "Y", "Lerp", "T"),
                    Wire("Lerp", "Result", "Position", "Y")
                ]
            ),
            p!(
                &[View, Inspector],
                &[Press("Lerp"), Type("A", "0"), Type("B", "5.5")]
            ),
            p!(&[View, Inspector], &[Press("Position"), Type("Z", "0.4")]),
            p!(
                &[TopBar, Inspector],
                &[Press("Play"), Press("Phones"), Slider("Turn right")]
            ),
        ],
        "phone_targets" => &[
            p!(
                &[Inspector],
                &[
                    Choose("Add a shape", "Ball (rings)"),
                    Press("Add"),
                    Type("Name", "Target")
                ]
            ),
            p!(&[Tools, View], &[Tool("Move"), Gizmo]),
            p!(&[Inspector], &[Open("Physics"), Tick("Trigger zone")]),
            p!(
                &[Library],
                &[
                    Press("Logic list"),
                    Choose("Game rules on", "Model: Target"),
                    Press("Add a behaviour")
                ]
            ),
            p!(
                &[Library, View],
                &[
                    Press("When something enters"),
                    Type("Search boxes", "buzz phone"),
                    Press("Buzz phone")
                ]
            ),
            p!(
                &[Library, View],
                &[Type("Search boxes", "destroy"), Press("Destroy")]
            ),
            p!(
                &[View],
                &[
                    Wire("When something enters", "Then", "Buzz phone", "Go"),
                    Wire("Buzz phone", "Then", "Destroy", "Go")
                ]
            ),
        ],
        "phone_targets_more" => &[
            p!(
                &[Library, Inspector],
                &[Press("Target"), Press("Duplicate")]
            ),
            p!(&[View], &[Gizmo]),
            p!(&[Inspector, View], &[Press("Duplicate"), Gizmo]),
            p!(
                &[TopBar, Inspector],
                &[Press("Play"), Press("Phones"), Slider("Turn right")]
            ),
        ],
        "fall_and_roll" => &[
            p!(
                &[TopBar, Tools, Inspector],
                &[
                    Choose("Add a shape", "Ball (rings)"),
                    Press("Add"),
                    Keys("F")
                ]
            ),
            p!(&[Tools, View], &[Tool("Move"), Gizmo]),
            p!(&[Inspector], &[Open("Physics"), Press("Pushed by physics")]),
            p!(&[TopBar], &[Press("Play"), Keys("F5")]),
        ],
        "choose_player" => &[
            p!(&[TopBar], &[Choose("Next to Play", "Third-person")]),
            p!(
                &[TopBar, Inspector],
                &[
                    Press("Characters and Rigging"),
                    Press("Ready-to-walk person")
                ]
            ),
            p!(
                &[TopBar, Library, Tools, View],
                &[Press("Ready-to-walk person"), Tool("Move"), Gizmo]
            ),
            p!(&[TopBar], &[Press("Play"), Keys("W A S D")]),
            p!(&[TopBar], &[Press("Stop"), Keys("Esc")]),
        ],
        "make_a_coin" => &[
            p!(
                &[TopBar, Tools, Inspector],
                &[
                    Tool("Look around"),
                    Choose("Add a shape", "Cylinder"),
                    Press("Add")
                ]
            ),
            p!(&[Tools, View], &[Tool("Resize"), Gizmo]),
            p!(&[Inspector], &[Open("Materials"), Colour("Material")]),
            p!(&[Inspector], &[Type("Name", "Coin")]),
            p!(&[Inspector], &[Open("Physics"), Tick("Trigger zone")]),
        ],
        "coin_notice" => &[
            p!(
                &[TopBar, Library],
                &[
                    Press("Logic"),
                    Choose("Game rules on", "Model: Coin"),
                    Press("Add a behaviour")
                ]
            ),
            p!(
                &[Library, View],
                &[Press("Boxes"), Press("When something enters")]
            ),
            p!(&[Library, View], &[Type("Search boxes", "if"), Press("If")]),
            p!(
                &[Library, View],
                &[
                    Type("Search boxes", "is the player"),
                    Press("Is the player")
                ]
            ),
            p!(
                &[View],
                &[
                    Press("Tidy up"),
                    Wire("When something enters", "Then", "If", "Go")
                ]
            ),
            p!(
                &[View],
                &[
                    Wire("When something enters", "Other", "Is the player", "Thing"),
                    Wire("Is the player", "Yes or no", "If", "Is it so")
                ]
            ),
        ],
        "coin_goes" => &[
            p!(
                &[TopBar, Library],
                &[
                    Press("Logic"),
                    Press("Logic list"),
                    Choose("Game rules on", "Model: Coin (1)")
                ]
            ),
            p!(
                &[Library, View],
                &[
                    Press("Boxes"),
                    Type("Search boxes", "play a sound"),
                    Press("Play a sound")
                ]
            ),
            p!(
                &[View],
                &[Press("Tidy up"), Wire("If", "Yes", "Play a sound", "Go")]
            ),
            p!(
                &[View, Inspector],
                &[Press("Play a sound"), Choose("Sound", "Coin")]
            ),
            p!(
                &[Library, View],
                &[Type("Search boxes", "send message"), Press("Send message")]
            ),
            p!(
                &[Library, View],
                &[Type("Search boxes", "destroy"), Press("Destroy")]
            ),
            p!(
                &[View],
                &[
                    Press("Tidy up"),
                    Wire("Play a sound", "Then", "Send message", "Go"),
                    Wire("Send message", "Then", "Destroy", "Go")
                ]
            ),
            p!(
                &[View, Inspector],
                &[
                    Press("Send message"),
                    Choose("Message", "New message..."),
                    Type("Message name", "Coin")
                ]
            ),
        ],
        "coin_count" => &[
            p!(
                &[Library],
                &[
                    Press("Logic list"),
                    Choose("Game rules on", "The whole scene"),
                    Press("Add a behaviour")
                ]
            ),
            p!(
                &[Library, View],
                &[Press("Boxes"), Press("When a message arrives")]
            ),
            p!(
                &[View, Inspector],
                &[Press("When a message arrives"), Choose("Message", "Coin")]
            ),
            p!(
                &[Library, View],
                &[
                    Type("Search boxes", "change variable"),
                    Press("Change variable")
                ]
            ),
            p!(
                &[View],
                &[
                    Press("Tidy up"),
                    Wire("When a message arrives", "Then", "Change variable", "Go")
                ]
            ),
            p!(&[TopBar], &[Press("Play")]),
        ],
        "win_screens" => &[
            p!(&[TopBar], &[Press("Menus and HUD")]),
            p!(
                &[Library],
                &[Press("Add a ready-made screen"), Press("Message")]
            ),
            p!(&[Inspector], &[Type("the screen's name", "You win")]),
            p!(
                &[Library],
                &[Press("Add a ready-made screen"), Press("Message")]
            ),
            p!(&[Inspector], &[Type("the screen's name", "Time's up")]),
            p!(
                &[Library, Inspector],
                &[
                    Press("Text: Title"),
                    Open("What it says"),
                    Type("What it says", "Time's up")
                ]
            ),
        ],
        "win_at_five" => &[
            p!(
                &[TopBar, Library],
                &[
                    Press("Logic"),
                    Press("Logic list"),
                    Choose("Game rules on", "The whole scene (1)")
                ]
            ),
            p!(
                &[Library, View],
                &[Press("Boxes"), Type("Search boxes", "if"), Press("If")]
            ),
            p!(
                &[View],
                &[
                    Press("Tidy up"),
                    Wire("Change variable", "Then", "If", "Go")
                ]
            ),
            p!(
                &[Library, View],
                &[Type("Search boxes", "variable"), Press("Variable")]
            ),
            p!(
                &[Library, View],
                &[Type("Search boxes", "is at least"), Press("Is at least")]
            ),
            p!(
                &[View],
                &[
                    Press("Tidy up"),
                    Wire("Variable", "Value", "Is at least", "A"),
                    Wire("Is at least", "Result", "If", "Is it so")
                ]
            ),
            p!(&[View, Inspector], &[Press("Is at least"), Type("B", "5")]),
        ],
        "win_shown" => &[
            p!(
                &[TopBar, Library],
                &[
                    Press("Logic"),
                    Press("Logic list"),
                    Choose("Game rules on", "The whole scene (1)")
                ]
            ),
            p!(
                &[Library, View],
                &[
                    Press("Boxes"),
                    Type("Search boxes", "show screen"),
                    Press("Show screen")
                ]
            ),
            p!(
                &[View],
                &[Press("Tidy up"), Wire("If", "Yes", "Show screen", "Go")]
            ),
            p!(
                &[View, Inspector],
                &[Press("Show screen"), Choose("Screen", "You win")]
            ),
            p!(
                &[Library, View],
                &[Type("Search boxes", "start timer"), Press("Start timer")]
            ),
            p!(
                &[View],
                &[
                    Press("Tidy up"),
                    Wire("Set variable", "Then", "Start timer", "Go")
                ]
            ),
            p!(
                &[View, Inspector],
                &[Press("Start timer"), Type("Seconds", "60")]
            ),
        ],
        "win_lose" => &[
            p!(
                &[TopBar, Library],
                &[
                    Press("Logic"),
                    Press("Logic list"),
                    Choose("Game rules on", "The whole scene (1)")
                ]
            ),
            p!(
                &[Library, View],
                &[
                    Press("Boxes"),
                    Type("Search boxes", "timer ends"),
                    Press("When a timer ends")
                ]
            ),
            p!(
                &[Library, View],
                &[Type("Search boxes", "show screen"), Press("Show screen")]
            ),
            p!(
                &[View],
                &[
                    Press("Tidy up"),
                    Wire("When a timer ends", "Then", "Show screen", "Go")
                ]
            ),
            p!(
                &[View, Inspector],
                &[Press("Show screen"), Choose("Screen", "Time's up")]
            ),
            p!(&[TopBar], &[Press("Play")]),
        ],
        "place_coins" => &[
            p!(
                &[TopBar, Tools, Library],
                &[Tool("Look around"), Press("Coin")]
            ),
            p!(&[Inspector], &[Press("Duplicate"), Keys("Shift+D")]),
            p!(&[View, Inspector], &[Gizmo, Press("Duplicate")]),
            p!(&[TopBar], &[Press("Play"), Keys("F5")]),
        ],
        "rule_in_csharp" => &[
            p!(
                &[TopBar, Library],
                &[Press("Logic"), Choose("Game rules on", "The whole scene")]
            ),
            p!(&[Library], &[Press("Add a C# script")]),
            p!(&[View], &[Code("ShowText(...)")]),
            p!(&[Inspector], &[Press("Check the script")]),
            p!(&[TopBar], &[Press("Play"), Keys("F5")]),
        ],
        "game_ui" => &[
            p!(&[TopBar], &[Press("Menus and HUD")]),
            p!(
                &[Library],
                &[Press("Add a ready-made screen"), Press("Main menu")]
            ),
            p!(
                &[Library],
                &[Press("Add a ready-made screen"), Press("HUD")]
            ),
            p!(&[Library], &[Press("Main menu"), Press("Text: Title")]),
            p!(
                &[Inspector],
                &[Open("What it says"), Type("What it says", "Coin hunt")]
            ),
            p!(&[Library], &[Press("HUD"), Press("Text: Score")]),
            p!(&[Inspector], &[Type("What it says", "Coins: {Score}")]),
        ],
        "game_ui_start" => &[
            p!(&[View], &[Choose("Look at it on", "Phone on its side")]),
            p!(
                &[TopBar, Library],
                &[
                    Press("Logic"),
                    Press("Logic list"),
                    Choose("Game rules on", "The whole scene (1)")
                ]
            ),
            p!(
                &[Library, View],
                &[
                    Press("Boxes"),
                    Type("Search boxes", "button is pressed"),
                    Press("When a button is pressed")
                ]
            ),
            p!(
                &[View, Inspector],
                &[Press("When a button is pressed"), Choose("Button", "Play")]
            ),
            p!(
                &[Library, View],
                &[Type("Search boxes", "set variable"), Press("Set variable")]
            ),
            p!(
                &[View],
                &[
                    Press("Tidy up"),
                    Wire("When a button is pressed", "Then", "Set variable", "Go")
                ]
            ),
            p!(
                &[View, Inspector],
                &[Press("Set variable"), Type("To", "0")]
            ),
            p!(&[TopBar], &[Press("Play")]),
        ],
        "painted_look" => &[
            p!(&[TopBar, Library], &[Press("Scene"), Press("Look")]),
            p!(&[Inspector], &[Press("Ink on paper")]),
            p!(&[Inspector, View], &[Press("Before"), Press("After")]),
            p!(
                &[Inspector],
                &[Open("Bands, lines and paper"), Slider("Outline width")]
            ),
            p!(&[TopBar], &[Press("Play"), Keys("F5")]),
        ],
        "make_an_effect" => &[
            p!(&[TopBar], &[Press("Effects")]),
            p!(
                &[Inspector, View],
                &[Open("Start from a preset"), Press("Sparks"), Press("Apply")]
            ),
            p!(&[Inspector], &[Open("How they look"), Press("Start again")]),
            p!(&[Inspector], &[Open("Files"), Press("Save effect...")]),
        ],
        "scene_sound" => &[
            p!(
                &[TopBar, Tools, Inspector],
                &[Press("Model"), Press("Add a sound...")]
            ),
            p!(&[Tools, View], &[Tool("Move"), Gizmo]),
            p!(
                &[Inspector, View],
                &[
                    Slider("Full volume within"),
                    Slider("Silent beyond"),
                    Press("Play")
                ]
            ),
            p!(
                &[TopBar, Inspector],
                &[Press("Sky and Weather"), Open("Sound")]
            ),
            p!(
                &[TopBar, Inspector, Bottom],
                &[
                    Press("Animate"),
                    Open("Add a track"),
                    Press("Add a sound file...")
                ]
            ),
        ],
        "make_a_sound" => &[
            p!(&[TopBar, Inspector], &[Press("Sound"), Press("Pickup")]),
            p!(
                &[Inspector],
                &[Slider("Pitch"), Open("Timing"), Slider("Fade out")]
            ),
            p!(&[Inspector], &[Press("Vary"), Press("Randomise")]),
            p!(
                &[Inspector],
                &[Type("Name", "Coin"), Press("Save to Library")]
            ),
            p!(
                &[Library, View],
                &[Press("Play a sound"), Press("Add a Library sound")]
            ),
        ],
        "render_pictures" => &[
            p!(&[TopBar, Tools], &[Press("Scene"), Tool("Render images")]),
            p!(
                &[Library],
                &[Press("Pine tree"), Keys("Ctrl+click"), Press("Boulder")]
            ),
            p!(&[Inspector], &[Press("Item icons"), Tick("256 px")]),
            p!(&[Inspector], &[Press("Preview")]),
            p!(
                &[Inspector],
                &[
                    Press("Save pictures"),
                    Open("More settings"),
                    Press("Choose…")
                ]
            ),
        ],
        "save_and_open" => &[
            p!(&[TopBar], &[Menu("File", "Save scene"), Keys("Ctrl+S")]),
            p!(&[TopBar], &[Look("Not saved")]),
            p!(&[TopBar], &[Menu("File", "Open scene..."), Keys("Ctrl+O")]),
            p!(&[TopBar], &[Menu("View", "Where you left off")]),
        ],
        "ai_agent" => &[
            p!(&[TopBar], &[Press("Settings")]),
            p!(&[TopBar], &[Tick("Let AI agents work in this window")]),
            p!(&[TopBar], &[Look("--mcp")]),
            p!(&[TopBar, Inspector], &[Look("purple bar"), Look("History")]),
            p!(&[TopBar], &[Press("Undo"), Keys("Ctrl+Z"), Press("Stop")]),
        ],
        "send_to_engine" => &[
            p!(&[TopBar], &[Press("Scene")]),
            p!(&[TopBar], &[Menu("File", "Export whole scene (.glb)")]),
            p!(&[TopBar], &[Menu("File", "Export scene for Godot")]),
            p!(
                &[Right],
                &[
                    Menu("TerraForge", "Open TerraForge window"),
                    Look("Start here"),
                    Press("Next step")
                ]
            ),
        ],
        "check_performance" => &[
            p!(
                &[Bottom, Right],
                &[Keys("Ctrl+Shift+P"), Menu("Help", "Performance")]
            ),
            p!(&[Right], &[Press("Phone")]),
            p!(&[Right, View], &[Look("Fine, Close or Over")]),
            p!(&[Right, Tools], &[Look("Over"), Tool("Prepare models")]),
            p!(&[Right], &[Open("Change the budgets"), Slider("number")]),
        ],
        "playtest" => &[
            p!(
                &[TopBar, View, Library],
                &[
                    Press("Logic"),
                    Look("Things to fix"),
                    Choose("Game rules on", "The whole scene")
                ]
            ),
            p!(&[TopBar], &[Press("Play"), Keys("F5")]),
            p!(
                &[Right],
                &[Keys("Ctrl+Shift+P"), Look("Fine, Close or Over")]
            ),
            p!(&[TopBar], &[Menu("File", "Save scene"), Keys("Ctrl+S")]),
        ],
        "look_inside" => &[
            p!(&[TopBar], &[Press("Play"), Keys("F5")]),
            p!(&[TopBar], &[Press("Stop"), Keys("Esc")]),
            p!(
                &[TopBar, Library],
                &[Press("Logic"), Choose("Game rules on", "Model: Coin")]
            ),
            p!(
                &[Library, View],
                &[Choose("Game rules on", "The whole scene")]
            ),
            p!(&[TopBar, Library, View], &[Press("Menus and HUD")]),
            p!(&[View, Inspector], &[Look("Seconds"), Press("Play")]),
        ],
        "build_game" => &[
            p!(&[TopBar, Right], &[Menu("File", "Build your game...")]),
            p!(
                &[Right],
                &[Type("Game name", "Coin hunt"), Press("Choose...")]
            ),
            p!(&[Right], &[Look("Before you build")]),
            p!(&[Right], &[Press("Build game")]),
            p!(&[Right], &[Press("Play the built game")]),
        ],
        "send_terrain_unity" => &[
            p!(&[TopBar], &[Press("Terrain")]),
            p!(
                &[Inspector],
                &[Open("Heightmap files"), Press("Export terrain for Unity")]
            ),
            p!(&[Bottom], &[Look("unity-import.txt")]),
        ],
        "send_model_unity" => &[
            p!(&[TopBar, Library], &[Press("Model")]),
            p!(
                &[Inspector],
                &[Open("Export"), Press("Export for Unity (.fbx)")]
            ),
            p!(
                &[TopBar, Tools, Library],
                &[Tool("Prepare models"), Press("Boulder")]
            ),
            p!(
                &[Inspector],
                &[Open("Send to Unity"), Press("Send to Unity")]
            ),
        ],
        "send_looks_unity" => &[
            p!(&[TopBar], &[Press("Materials")]),
            p!(&[Library], &[Press("New material")]),
            p!(
                &[Inspector],
                &[Open("Export for Unity"), Press("Export for Unity")]
            ),
            p!(&[View, Inspector], &[Press("Textures"), Open("Use it")]),
        ],
        "send_look_effect_unity" => &[
            p!(&[TopBar, Library], &[Press("Scene"), Press("Look")]),
            p!(&[Inspector], &[Press("Ink on paper")]),
            p!(
                &[TopBar],
                &[Menu("File", "Export look for Unity (look.json)")]
            ),
            p!(&[TopBar, Inspector], &[Press("Effects"), Press("Sparks")]),
            p!(&[Inspector], &[Open("Files"), Press("Export for Unity")]),
        ],
        "send_shot_unity" => &[
            p!(&[TopBar, Bottom], &[Press("Animate")]),
            p!(&[Inspector], &[Press("Slow push in")]),
            p!(
                &[Inspector],
                &[Open("Unity"), Press("Export timeline for Unity")]
            ),
            p!(
                &[TopBar],
                &[Menu("File", "Export character for Unity (.glb)")]
            ),
        ],
        "send_screens" => &[
            p!(
                &[TopBar, Library],
                &[Press("Menus and HUD"), Press("Add a ready-made screen")]
            ),
            p!(
                &[TopBar],
                &[Menu("File", "Export game UI for Godot and Unity")]
            ),
            p!(&[Bottom], &[Look(".tscn")]),
        ],
        _ => return None,
    })
}

/// What to draw for step `i` of `def`: its picture, or for a Show me how
/// walk (which has none of its own) one made from where the step happens.
pub(super) fn picture_for(def: &GuideDef, i: usize, step: &Step) -> (Vec<Area>, Vec<Do>) {
    if let Some(p) = pictures(def.id).and_then(|ps| ps.get(i)) {
        return (p.areas.to_vec(), p.does.to_vec());
    }
    match step.sign {
        Sign::Mode(m) => return (vec![TopBar], vec![Press(m.label())]),
        Sign::Tool(t) => return (vec![Tools], vec![Tool(t.label())]),
        Sign::Playing => return (vec![TopBar], vec![Press("Play"), Keys("F5")]),
        _ => {}
    }
    match step.place {
        Some(super::Place { tool: Some(t), .. }) => (vec![Tools, View], vec![Tool(t.label())]),
        _ => (vec![Inspector], vec![Look(step.name)]),
    }
}

/// The colours: blue for where, gold for what to do, and the window's own
/// greys from the theme, so the picture looks like the app in dark and light.
pub(super) struct Ink {
    pub blue: Color32,
    pub gold: Color32,
    pub text: Color32,
    pub faint: Color32,
    pub panel: Color32,
    pub line: Color32,
    /// Words on blue and on gold.
    pub on_blue: Color32,
    pub window: Color32,
    pub bar_row: Color32,
    pub button: Color32,
    pub bar: Color32,
    pub menu: Color32,
    pub sky: Color32,
    pub ground: Color32,
    pub guide: Color32,
    pub callout: Color32,
}

impl Ink {
    pub(super) fn new(v: &egui::Visuals) -> Self {
        let dark = v.dark_mode;
        let blue = if dark {
            Color32::from_rgb(98, 160, 225)
        } else {
            Color32::from_rgb(40, 110, 190)
        };
        let mix = |a: Color32, b: Color32, t: f32| a.lerp_to_gamma(b, t);
        Self {
            blue,
            gold: if dark {
                Color32::from_rgb(232, 180, 76)
            } else {
                Color32::from_rgb(176, 118, 10)
            },
            text: v.text_color(),
            faint: v.weak_text_color(),
            panel: mix(v.panel_fill, v.text_color(), 0.03),
            line: v.widgets.noninteractive.bg_stroke.color,
            on_blue: if dark {
                Color32::from_rgb(24, 26, 30)
            } else {
                Color32::WHITE
            },
            window: v.extreme_bg_color,
            bar_row: v.window_fill,
            button: v.widgets.inactive.weak_bg_fill,
            bar: mix(v.panel_fill, v.text_color(), 0.14),
            menu: v.window_fill,
            sky: mix(v.extreme_bg_color, Color32::from_rgb(90, 120, 160), 0.25),
            ground: mix(v.extreme_bg_color, Color32::from_rgb(90, 130, 80), 0.3),
            guide: mix(v.panel_fill, blue, 0.08),
            callout: mix(v.panel_fill, v.extreme_bg_color, 0.3),
        }
    }
}

pub(super) const ROW: f32 = 28.0;

/// The picture's height for a width: the window's shape.
pub fn height_for(width: f32, window: Vec2) -> f32 {
    width * window.y / window.x.max(1.0)
}

/// The mode a step happens in: its own, or the last one a step before it
/// went to, or Scene.
fn mode_at(def: &GuideDef, i: usize) -> crate::layout::Mode {
    def.steps[..=i.min(def.steps.len().saturating_sub(1))]
        .iter()
        .rev()
        .find_map(|s| match (s.place, s.sign) {
            (Some(p), _) => Some(p.mode),
            (None, Sign::Mode(m)) => Some(m),
            _ => None,
        })
        .unwrap_or(crate::layout::Mode::Scene)
}

/// The tool picked at step `i`, if the step names one.
fn tool_at(def: &GuideDef, i: usize) -> Option<crate::app::Tool> {
    let s = def.steps.get(i)?;
    match (s.place, s.sign) {
        (Some(super::Place { tool: Some(t), .. }), _) => Some(t),
        (_, Sign::Tool(t)) => Some(t),
        _ => None,
    }
}

/// The lines under step `i`'s picture: what to do, numbered as its rings.
pub fn lines(def: &GuideDef, i: usize, step: &Step, shown: &dyn Fn(&str) -> String) -> Vec<String> {
    let (areas, does) = picture_for(def, i, step);
    does.iter()
        .map(|d| super::screen::line(*d, &areas, step.how, shown))
        .collect()
}

/// Draw step `i`'s picture `width` wide: the whole window, with rings on
/// what to do. `window` is the real window's size, for its shape and for
/// the mode tabs' short names. Returns the picture, to press for a big one.
pub fn show_sized(
    ui: &mut egui::Ui,
    def: &GuideDef,
    i: usize,
    step: &Step,
    width: f32,
    window: Vec2,
    shown: &dyn Fn(&str) -> String,
) -> egui::Response {
    let (areas, does) = picture_for(def, i, step);
    // The overview, then one shot for each thing to do.
    if let Some(shots) = real_shots(def.id, i).filter(|s| s.len() == does.len() + 1) {
        return show_real(ui, def.id, i, shots, width, &does, &areas, step, shown);
    }
    let size = Vec2::new(width, height_for(width, window));
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    let ink = Ink::new(ui.visuals());
    let scene = super::screen::Scene {
        mode: mode_at(def, i),
        tool: tool_at(def, i),
        areas: &areas,
        does: &does,
        short_modes: window.x < crate::layout::NARROW_MODE_ROW,
        words: step.how,
    };
    super::screen::draw(&ui.painter_at(rect), rect, &scene, &ink, shown);
    // Screen readers hear the picture as the things to do.
    let words: Vec<String> = does
        .iter()
        .map(|d| super::screen::line(*d, &areas, step.how, shown))
        .collect();
    response.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::Role::Image,
            true,
            format!("Picture of the window: {}", words.join(", ")),
        )
    });
    response
}

/// Step `i`'s real pictures, if the run-through saved them: the whole window
/// with the places outlined, then one for each thing to do, cut from the
/// real window (guide/real.rs).
pub fn real_shots(guide: &str, i: usize) -> Option<&'static [&'static [u8]]> {
    super::real::REAL
        .iter()
        .find(|(g, step, _)| *g == guide && *step == i + 1)
        .map(|(_, _, shots)| *shots)
}

/// The real pictures, one under the other, each at most twice its own size
/// so its words stay sharp. Returns them as one picture, to press.
#[allow(clippy::too_many_arguments)]
fn show_real(
    ui: &mut egui::Ui,
    guide: &str,
    i: usize,
    shots: &[&[u8]],
    width: f32,
    does: &[Do],
    areas: &[Area],
    step: &Step,
    shown: &dyn Fn(&str) -> String,
) -> egui::Response {
    let textures: Vec<egui::TextureHandle> = shots
        .iter()
        .enumerate()
        .filter_map(|(k, bytes)| real_texture(ui.ctx(), guide, i, k, bytes))
        .collect();
    let sizes: Vec<Vec2> = textures
        .iter()
        .map(|t| {
            let s = t.resolution_vec2();
            s * (width / s.x).min(2.0)
        })
        .collect();
    let gap = 6.0;
    let total = Vec2::new(
        width,
        sizes.iter().map(|s| s.y).sum::<f32>() + gap * sizes.len().saturating_sub(1) as f32,
    );
    let (rect, response) = ui.allocate_exact_size(total, egui::Sense::click());
    let mut y = rect.top();
    for (t, s) in textures.iter().zip(&sizes) {
        let r = Rect::from_min_size(Pos2::new(rect.left(), y), *s);
        ui.painter().image(
            t.id(),
            r,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
        y += s.y + gap;
    }
    let words: Vec<String> = does
        .iter()
        .map(|d| super::screen::line(*d, areas, step.how, shown))
        .collect();
    response.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::Role::Image,
            true,
            format!("Pictures of the window: {}", words.join(", ")),
        )
    });
    response
}

/// A real picture as a texture, made once and kept in egui's memory.
fn real_texture(
    ctx: &egui::Context,
    guide: &str,
    i: usize,
    k: usize,
    bytes: &[u8],
) -> Option<egui::TextureHandle> {
    let id = egui::Id::unique(("guide_real_shot", guide, i, k));
    if let Some(t) = ctx.data(|d| d.get_temp::<egui::TextureHandle>(id)) {
        return Some(t);
    }
    let img = image::load_from_memory(bytes).ok()?.to_rgba8();
    let size = [img.width() as usize, img.height() as usize];
    let color = egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw());
    let t = ctx.load_texture(
        format!("guide {guide} {i} {k}"),
        color,
        egui::TextureOptions::LINEAR,
    );
    ctx.data_mut(|d| d.insert_temp(id, t.clone()));
    Some(t)
}

/// Step `i`'s picture across the width of `ui`.
pub fn show(
    ui: &mut egui::Ui,
    def: &GuideDef,
    i: usize,
    step: &Step,
    shown: &dyn Fn(&str) -> String,
) -> egui::Response {
    let width = ui.available_width().max(160.0);
    let window = ui.ctx().content_rect().size();
    let window = if window.x > 100.0 && window.y > 100.0 {
        window
    } else {
        super::screen::WINDOW
    };
    show_sized(ui, def, i, step, width, window, shown)
}

/// The mouse pointer, its tip at `at`.
fn mouse(p: &egui::Painter, at: Pos2) {
    let pts = [
        at,
        at + Vec2::new(0.0, 13.0),
        at + Vec2::new(3.5, 9.5),
        at + Vec2::new(7.0, 15.0),
        at + Vec2::new(9.0, 14.0),
        at + Vec2::new(5.5, 8.5),
        at + Vec2::new(10.0, 8.5),
    ];
    p.add(Shape::convex_polygon(
        vec![pts[0], pts[1], pts[2], pts[6]],
        Color32::WHITE,
        Stroke::NONE,
    ));
    p.add(Shape::convex_polygon(
        vec![pts[2], pts[3], pts[4], pts[5]],
        Color32::WHITE,
        Stroke::NONE,
    ));
    p.add(Shape::closed_line(
        pts.to_vec(),
        Stroke::new(1.0, Color32::BLACK),
    ));
}

/// A control with its name, outlined in gold; returns its rectangle.
fn control(p: &egui::Painter, at: Pos2, max: f32, text: &str, ink: &Ink, round: f32) -> Rect {
    let font = FontId::proportional(13.0);
    let galley = p.layout_no_wrap(text.to_owned(), font, ink.text);
    let w = (galley.size().x + 16.0).min(max);
    let r = Rect::from_min_size(at, Vec2::new(w, 22.0));
    p.rect(
        r,
        round,
        ink.panel,
        Stroke::new(1.6, ink.gold),
        StrokeKind::Inside,
    );
    let clip = p.with_clip_rect(r.shrink(2.0));
    clip.galley(
        r.left_center() + Vec2::new(8.0, -galley.size().y / 2.0),
        galley,
        ink.text,
    );
    r
}

fn note(p: &egui::Painter, at: Pos2, text: &str, ink: &Ink) {
    p.text(
        at,
        Align2::LEFT_CENTER,
        text,
        FontId::proportional(11.0),
        ink.gold,
    );
}

/// A row of ground, for strokes and clicks.
fn ground(p: &egui::Painter, r: Rect, ink: &Ink) -> Vec<Pos2> {
    let n = 24;
    let pts: Vec<Pos2> = (0..=n)
        .map(|k| {
            let t = k as f32 / n as f32;
            let h = (t * 5.5).sin() * 0.18 + (t * 2.0 + 0.5).sin() * 0.22;
            Pos2::new(
                r.left() + t * r.width(),
                r.bottom() - r.height() * 0.62 * (0.42 + h),
            )
        })
        .collect();
    // A filled hill outline, drawn as strips so it needn't be convex.
    for w in pts.windows(2) {
        p.add(Shape::convex_polygon(
            vec![
                w[0],
                w[1],
                Pos2::new(w[1].x, r.bottom()),
                Pos2::new(w[0].x, r.bottom()),
            ],
            ink.line,
            Stroke::NONE,
        ));
    }
    p.add(Shape::line(pts.clone(), Stroke::new(1.2, ink.faint)));
    pts
}

fn arrow(p: &egui::Painter, from: Pos2, to: Pos2, colour: Color32) {
    p.line_segment([from, to], Stroke::new(2.0, colour));
    let d = (to - from).normalized();
    let side = Vec2::new(-d.y, d.x);
    p.add(Shape::convex_polygon(
        vec![to, to - d * 7.0 + side * 4.0, to - d * 7.0 - side * 4.0],
        colour,
        Stroke::NONE,
    ));
}

/// A Logic box drawn with its title and one named dot: on its right edge
/// (where a link starts) or its left edge (where it ends).
#[allow(clippy::too_many_arguments)]
fn wire_box(
    p: &egui::Painter,
    at: Pos2,
    w: f32,
    title: &str,
    dot: &str,
    left: bool,
    ink: &Ink,
    colour: Color32,
) -> Rect {
    let r = Rect::from_min_size(at, Vec2::new(w, 34.0));
    p.rect(
        r,
        4.0,
        ink.panel,
        Stroke::new(1.4, colour),
        StrokeKind::Inside,
    );
    let clip = p.with_clip_rect(r.shrink(2.0));
    clip.text(
        r.left_top() + Vec2::new(6.0, 3.0),
        Align2::LEFT_TOP,
        title,
        FontId::proportional(11.0),
        ink.text,
    );
    let y = r.bottom() - 8.0;
    if left {
        p.circle_filled(Pos2::new(r.left(), y), 3.5, ink.gold);
        clip.text(
            Pos2::new(r.left() + 7.0, y),
            Align2::LEFT_CENTER,
            dot,
            FontId::proportional(11.0),
            ink.gold,
        );
    } else {
        p.circle_filled(Pos2::new(r.right(), y), 3.5, ink.gold);
        clip.text(
            Pos2::new(r.right() - 7.0, y),
            Align2::RIGHT_CENTER,
            dot,
            FontId::proportional(11.0),
            ink.gold,
        );
    }
    r
}

pub(super) fn draw_do(
    p: &egui::Painter,
    r: Rect,
    d: Do,
    ink: &Ink,
    shown: &dyn Fn(&str) -> String,
) {
    let at = r.left_top() + Vec2::new(0.0, 3.0);
    let max = r.width();
    match d {
        Press(n) => {
            let c = control(p, at, max, &shown(n), ink, 4.0);
            mouse(p, c.right_bottom() - Vec2::new(8.0, 9.0));
        }
        Tool(n) => {
            let icon = Rect::from_min_size(at, Vec2::splat(22.0));
            p.rect(
                icon,
                4.0,
                ink.blue.gamma_multiply(0.35),
                Stroke::new(1.6, ink.gold),
                StrokeKind::Inside,
            );
            p.circle_stroke(icon.center(), 5.0, Stroke::new(1.4, ink.text));
            mouse(p, icon.right_bottom() - Vec2::new(8.0, 9.0));
            p.text(
                icon.right_center() + Vec2::new(10.0, 0.0),
                Align2::LEFT_CENTER,
                shown(n),
                FontId::proportional(13.0),
                ink.text,
            );
        }
        Menu(menu, item) => {
            let head = control(p, at, max, menu, ink, 3.0);
            let font = FontId::proportional(13.0);
            let item_w = p
                .layout_no_wrap(shown(item), font.clone(), ink.text)
                .size()
                .x
                .min(max - 14.0);
            let list = Rect::from_min_size(
                head.left_bottom() + Vec2::new(0.0, 2.0),
                Vec2::new(item_w + 18.0, 20.0),
            );
            p.rect(
                list,
                3.0,
                ink.panel,
                Stroke::new(1.0, ink.line),
                StrokeKind::Inside,
            );
            let row = list.shrink(2.0);
            p.rect_stroke(row, 3.0, Stroke::new(1.6, ink.gold), StrokeKind::Inside);
            let clip = p.with_clip_rect(row);
            clip.text(
                row.left_center() + Vec2::new(6.0, 0.0),
                Align2::LEFT_CENTER,
                shown(item),
                font,
                ink.text,
            );
            mouse(p, row.right_center() - Vec2::new(10.0, 2.0));
        }
        Tick(n) => {
            let b = Rect::from_min_size(at + Vec2::new(0.0, 3.0), Vec2::splat(16.0));
            p.rect(
                b,
                3.0,
                ink.panel,
                Stroke::new(1.6, ink.gold),
                StrokeKind::Inside,
            );
            p.add(Shape::line(
                vec![
                    b.left_center() + Vec2::new(3.0, 0.0),
                    b.center_bottom() - Vec2::new(1.0, 4.0),
                    b.right_top() + Vec2::new(-3.0, 3.0),
                ],
                Stroke::new(2.0, ink.gold),
            ));
            p.text(
                b.right_center() + Vec2::new(8.0, 0.0),
                Align2::LEFT_CENTER,
                shown(n),
                FontId::proportional(13.0),
                ink.text,
            );
            mouse(p, b.center());
        }
        Type(label, text) => {
            let font = FontId::proportional(12.0);
            p.text(
                at + Vec2::new(0.0, 11.0),
                Align2::LEFT_CENTER,
                shown(label),
                font,
                ink.faint,
            );
            let lw = p
                .layout_no_wrap(shown(label), FontId::proportional(12.0), ink.faint)
                .size()
                .x;
            let fx = (lw + 8.0).min(max * 0.5);
            let field = Rect::from_min_size(
                at + Vec2::new(fx, 0.0),
                Vec2::new((max - fx).clamp(40.0, 150.0), 22.0),
            );
            p.rect(
                field,
                3.0,
                ink.panel,
                Stroke::new(1.6, ink.gold),
                StrokeKind::Inside,
            );
            let clip = p.with_clip_rect(field.shrink(2.0));
            let g = clip.layout_no_wrap(text.to_owned(), FontId::proportional(13.0), ink.text);
            let tx = field.left() + 6.0;
            let gw = g.size().x;
            clip.galley(
                Pos2::new(tx, field.center().y - g.size().y / 2.0),
                g,
                ink.text,
            );
            let caret = (tx + gw + 2.0).min(field.right() - 3.0);
            p.line_segment(
                [
                    Pos2::new(caret, field.top() + 4.0),
                    Pos2::new(caret, field.bottom() - 4.0),
                ],
                Stroke::new(1.4, ink.gold),
            );
        }
        Open(n) => {
            let tri = at + Vec2::new(6.0, 11.0);
            p.add(Shape::convex_polygon(
                vec![
                    tri + Vec2::new(-4.0, -5.0),
                    tri + Vec2::new(4.0, 0.0),
                    tri + Vec2::new(-4.0, 5.0),
                ],
                ink.gold,
                Stroke::NONE,
            ));
            let r2 = Rect::from_min_size(at, Vec2::new(max.min(230.0), 22.0));
            p.rect_stroke(
                r2,
                3.0,
                Stroke::new(1.0, ink.gold.gamma_multiply(0.6)),
                StrokeKind::Inside,
            );
            let clip = p.with_clip_rect(r2.shrink(2.0));
            clip.text(
                at + Vec2::new(16.0, 11.0),
                Align2::LEFT_CENTER,
                shown(n),
                FontId::proportional(13.0),
                ink.text,
            );
            mouse(p, tri + Vec2::new(2.0, 2.0));
        }
        Choose(label, value) => {
            p.text(
                at + Vec2::new(0.0, 4.0),
                Align2::LEFT_CENTER,
                shown(label),
                FontId::proportional(11.0),
                ink.faint,
            );
            // Room after the words for the list's arrow.
            let words = format!("{}    ", shown(value));
            let c = control(p, at + Vec2::new(0.0, 12.0), max - 18.0, &words, ink, 3.0);
            let tri = c.right_center() + Vec2::new(-8.0, 0.0);
            p.add(Shape::convex_polygon(
                vec![
                    tri + Vec2::new(-4.0, -2.0),
                    tri + Vec2::new(4.0, -2.0),
                    tri + Vec2::new(0.0, 3.0),
                ],
                ink.text,
                Stroke::NONE,
            ));
            mouse(p, c.right_bottom() - Vec2::new(14.0, 8.0));
        }
        Slider(n) => {
            let track_w = (max * 0.45).clamp(60.0, 120.0);
            let y = at.y + 11.0;
            p.line_segment(
                [Pos2::new(at.x, y), Pos2::new(at.x + track_w, y)],
                Stroke::new(3.0, ink.line),
            );
            let knob = Pos2::new(at.x + track_w * 0.6, y);
            p.circle_filled(knob, 7.0, ink.panel);
            p.circle_stroke(knob, 7.0, Stroke::new(1.8, ink.gold));
            arrow(
                p,
                knob + Vec2::new(10.0, -9.0),
                knob + Vec2::new(26.0, -9.0),
                ink.gold,
            );
            mouse(p, knob + Vec2::new(-1.0, 1.0));
            let clip = p.with_clip_rect(Rect::from_min_max(
                Pos2::new(at.x + track_w + 10.0, r.top()),
                r.max,
            ));
            clip.text(
                Pos2::new(at.x + track_w + 12.0, y),
                Align2::LEFT_CENTER,
                shown(n),
                FontId::proportional(13.0),
                ink.text,
            );
        }
        Colour(n) => {
            let sw = Rect::from_min_size(at, Vec2::new(30.0, 20.0));
            p.rect(
                sw,
                3.0,
                Color32::from_rgb(232, 180, 40),
                Stroke::new(1.6, ink.gold),
                StrokeKind::Inside,
            );
            p.text(
                sw.right_center() + Vec2::new(8.0, 0.0),
                Align2::LEFT_CENTER,
                shown(n),
                FontId::proportional(13.0),
                ink.text,
            );
            mouse(p, sw.center());
        }
        Keys(keys) => {
            let mut x = at.x;
            for k in keys.split(' ') {
                let g = p.layout_no_wrap(k.to_owned(), FontId::monospace(12.0), ink.text);
                let kr = Rect::from_min_size(
                    Pos2::new(x, at.y + 1.0),
                    Vec2::new(g.size().x + 12.0, 20.0),
                );
                if kr.right() > r.right() {
                    break;
                }
                p.rect(
                    kr,
                    4.0,
                    ink.panel,
                    Stroke::new(1.4, ink.gold),
                    StrokeKind::Inside,
                );
                p.galley(kr.center() - g.size() / 2.0, g, ink.text);
                x = kr.right() + 5.0;
            }
            if x + 30.0 < r.right() {
                note(p, Pos2::new(x + 4.0, at.y + 11.0), "keys", ink);
            }
        }
        Look(n) => {
            let r2 = Rect::from_min_size(at, Vec2::new(max.min(220.0), 22.0));
            p.rect(
                r2,
                3.0,
                ink.blue.gamma_multiply(0.18),
                Stroke::new(1.0, ink.blue),
                StrokeKind::Inside,
            );
            let clip = p.with_clip_rect(r2.shrink(2.0));
            clip.text(
                r2.left_center() + Vec2::new(26.0, 0.0),
                Align2::LEFT_CENTER,
                shown(n),
                FontId::proportional(13.0),
                ink.text,
            );
            // An eye: read this.
            let eye = r2.left_center() + Vec2::new(12.0, 0.0);
            p.add(Shape::closed_line(
                vec![
                    eye + Vec2::new(-7.0, 0.0),
                    eye + Vec2::new(0.0, -4.5),
                    eye + Vec2::new(7.0, 0.0),
                    eye + Vec2::new(0.0, 4.5),
                ],
                Stroke::new(1.2, ink.gold),
            ));
            p.circle_filled(eye, 2.0, ink.gold);
        }
        Code(n) => {
            let r2 = Rect::from_min_size(at, Vec2::new(max.min(220.0), 22.0));
            p.rect(
                r2,
                3.0,
                ink.panel,
                Stroke::new(1.0, ink.line),
                StrokeKind::Inside,
            );
            let g = p.layout_no_wrap(n.to_owned(), FontId::monospace(12.0), ink.gold);
            let gw = g.size().x;
            p.galley(
                r2.left_center() + Vec2::new(8.0, -g.size().y / 2.0),
                g,
                ink.gold,
            );
            let caret = r2.left() + 10.0 + gw;
            p.line_segment(
                [
                    Pos2::new(caret, r2.top() + 4.0),
                    Pos2::new(caret, r2.bottom() - 4.0),
                ],
                Stroke::new(1.4, ink.gold),
            );
            note(p, Pos2::new(caret + 8.0, r2.center().y), "type", ink);
        }
        Stroke | Click | Points | DragBox => {
            let area =
                Rect::from_min_max(at, Pos2::new(r.right().min(at.x + 240.0), r.bottom() - 3.0));
            let pts = ground(p, area, ink);
            let on = |t: f32| pts[((pts.len() - 1) as f32 * t) as usize];
            match d {
                Stroke => {
                    let (a, b) = (on(0.3), on(0.62));
                    arrow(
                        p,
                        a - Vec2::new(0.0, 4.0),
                        b - Vec2::new(0.0, 4.0),
                        ink.gold,
                    );
                    mouse(p, b - Vec2::new(0.0, 4.0));
                    note(
                        p,
                        Pos2::new(area.left() + 4.0, area.top() + 7.0),
                        "hold the left button and drag",
                        ink,
                    );
                }
                Click => {
                    let c = on(0.45);
                    p.circle_stroke(c, 7.0, Stroke::new(1.8, ink.gold));
                    p.circle_stroke(c, 12.0, Stroke::new(1.0, ink.gold.gamma_multiply(0.6)));
                    mouse(p, c);
                    note(
                        p,
                        Pos2::new(area.left() + 4.0, area.top() + 7.0),
                        "click here",
                        ink,
                    );
                }
                Points => {
                    let dots: Vec<Pos2> = [0.15, 0.35, 0.55, 0.75].iter().map(|t| on(*t)).collect();
                    p.add(Shape::line(dots.clone(), Stroke::new(2.0, ink.blue)));
                    for (k, d) in dots.iter().enumerate() {
                        p.circle_filled(*d, 4.0, ink.gold);
                        p.text(
                            *d - Vec2::new(0.0, 10.0),
                            Align2::CENTER_BOTTOM,
                            format!("{}", k + 1),
                            FontId::proportional(10.0),
                            ink.gold,
                        );
                    }
                    mouse(p, dots[3]);
                    note(
                        p,
                        Pos2::new(area.left() + 4.0, area.top() + 7.0),
                        "click point after point",
                        ink,
                    );
                }
                _ => {
                    let a = on(0.25) - Vec2::new(0.0, 22.0);
                    let b = on(0.6) + Vec2::new(0.0, 4.0);
                    let sel = Rect::from_two_pos(a, b);
                    p.rect(
                        sel,
                        0.0,
                        ink.blue.gamma_multiply(0.25),
                        Stroke::new(1.4, ink.gold),
                        StrokeKind::Inside,
                    );
                    mouse(p, b);
                    note(
                        p,
                        Pos2::new(area.left() + 4.0, area.top() + 7.0),
                        "drag a box",
                        ink,
                    );
                }
            }
        }
        Gizmo => {
            let c = Pos2::new(at.x + 40.0, r.bottom() - 14.0);
            p.circle_filled(c, 9.0, Color32::from_rgb(220, 170, 50));
            arrow(
                p,
                c,
                c + Vec2::new(34.0, 8.0),
                Color32::from_rgb(220, 70, 60),
            );
            arrow(
                p,
                c,
                c + Vec2::new(-26.0, 10.0),
                Color32::from_rgb(70, 120, 230),
            );
            arrow(
                p,
                c,
                c + Vec2::new(0.0, -36.0),
                Color32::from_rgb(80, 190, 90),
            );
            mouse(p, c + Vec2::new(0.0, -30.0));
            arrow(
                p,
                c + Vec2::new(12.0, -12.0),
                c + Vec2::new(12.0, -40.0),
                ink.gold,
            );
            note(p, c + Vec2::new(46.0, -22.0), "drag an arrow", ink);
        }
        Wire(a, from, b, to) => {
            let w = ((max - 26.0) / 2.0).min(130.0);
            let ra = wire_box(
                p,
                at + Vec2::new(4.0, 14.0),
                w,
                a,
                from,
                false,
                ink,
                ink.blue,
            );
            let rb = wire_box(
                p,
                Pos2::new(ra.right() + 18.0, at.y + 4.0),
                w,
                b,
                to,
                true,
                ink,
                ink.gold,
            );
            let (pa, pb) = (
                ra.right_bottom() - Vec2::new(0.0, 8.0),
                rb.left_bottom() - Vec2::new(0.0, 8.0),
            );
            p.add(Shape::line(
                vec![pa, pa + Vec2::new(9.0, 0.0), pb - Vec2::new(9.0, 0.0), pb],
                Stroke::new(2.0, ink.gold),
            ));
            mouse(p, pb);
        }
    }
}
