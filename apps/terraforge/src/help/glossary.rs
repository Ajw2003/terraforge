//! The Glossary: key words in plain language, and finding them in a hover note.
//!
//! [`GLOSSARY`] is the one list. Each entry has the word as shown, one plain
//! sentence, and the spellings that count as that word in a hover note.
//! [`find_terms`] looks for those spellings: whole words, any case, with a
//! plural "s" or "es" allowed, and a multi-word spelling only as a phrase.

/// One word in the Glossary.
#[derive(Clone, Copy, Debug)]
pub struct Term {
    /// The word as the Glossary shows it.
    pub word: &'static str,
    /// One plain sentence.
    pub meaning: &'static str,
    /// Lower-case spellings that count as this word in a hover note. Words
    /// in a spelling are split by spaces; a hyphen in a note splits words too.
    pub spellings: &'static [&'static str],
}

const fn t(word: &'static str, meaning: &'static str, spellings: &'static [&'static str]) -> Term {
    Term {
        word,
        meaning,
        spellings,
    }
}

/// Every Glossary word. Kept in alphabetical order (a test checks).
pub const GLOSSARY: &[Term] = &[
    t(
        "Action",
        "A box in a Logic graph that makes something happen, such as Move or Show text.",
        &["action", "actions"],
    ),
    t(
        "Ambient occlusion",
        "Darkening where light hardly reaches, such as the gaps between bricks.",
        &["ambient occlusion"],
    ),
    t(
        "Anchor",
        "The point of the screen or its parent that a menu, score or button sticks to, so it stays in its corner on every screen size.",
        &["anchor", "anchors"],
    ),
    t(
        "Autosave",
        "A copy of the scene TerraForge keeps every few minutes while there are changes, so little is lost if it closes.",
        &["autosave"],
    ),
    t(
        "Base colour",
        "The colour of a surface with no light or shadow on it.",
        &["base colour", "base color", "albedo"],
    ),
    t(
        "Behaviour",
        "A set of game rules on a thing or on the whole scene: a Logic graph or a C# script.",
        &["behaviour", "behaviours", "behavior"],
    ),
    t(
        "Bevel",
        "Rounds or cuts off edges, with a width and a number of steps.",
        &["bevel"],
    ),
    t(
        "Biome",
        "A kind of place, such as a lake shore or a pine slope, with its own plants, objects and ground paint.",
        &["biome"],
    ),
    t(
        "Biome rule",
        "One line of a biome: what it places (plants, objects or paint), how much, and where.",
        &["biome rule"],
    ),
    t(
        "Bone",
        "One stiff part of a skeleton that moves the part of the model around it.",
        &["bone"],
    ),
    t(
        "Brush",
        "A circle you drag over the scene that changes what is under it.",
        &["brush"],
    ),
    t(
        "C# types",
        "What a value holds, by its C# name: int (a whole number), float (a number with a point, Unity's usual number), double (a float with more digits), bool (true or false), string (text) and char (one letter).",
        &["int", "ints", "float", "floats", "bool", "string", "char"],
    ),
    t(
        "Camera cut",
        "A jump from one camera to another at a moment in the shot.",
        &["camera cut"],
    ),
    t(
        "Cast",
        "Turning a value into another type on purpose, such as (int)2.9, which gives 2. C# needs one where a value could lose something, so Logic has Convert boxes for it.",
        &["cast", "casts"],
    ),
    t(
        "Clip",
        "A recorded animation, such as a walk, that can be played on a character.",
        &["clip"],
    ),
    t(
        "Collision shape",
        "The simple shape (a box, ball or capsule, or the model itself) that stands in for a thing when other things bump into it.",
        &["collision shape", "collider"],
    ),
    t(
        "Constant",
        "A field that never changes while playing (C# const), such as a speed you only tune by hand.",
        &["constant", "constants"],
    ),
    t(
        "Detail levels (LOD)",
        "Simpler copies of a model that a game draws when the model is small on screen.",
        &["detail level", "lod"],
    ),
    t(
        "Distance from water",
        "How far a spot is from the nearest lake or river, in metres.",
        &["distance from water"],
    ),
    t(
        "Draw call",
        "One request from a game to the graphics card to draw something. Each one costs the processor time, so a phone manages far fewer than a PC.",
        &["draw call"],
    ),
    t(
        "Easing",
        "How a value speeds up or slows down between two keyframes, such as a smooth start.",
        &["easing"],
    ),
    t(
        "Emitter",
        "The part of an effect that makes one kind of particle.",
        &["emitter"],
    ),
    t(
        "Enum",
        "A type with a set of named values, like Weapon with Sword, Bow and Wand. A variable of that type holds one of them. Written enum in C#.",
        &["enum", "enums"],
    ),
    t(
        "Erosion",
        "Wearing the ground down the way rain and crumbling rock do.",
        &["erosion", "erode"],
    ),
    t(
        "Event",
        "Something that happens while playing, such as a key being pressed. A When box starts its chain on it.",
        &["event", "events"],
    ),
    t(
        "Extrude",
        "Pulls faces, edges or points out, making new sides.",
        &["extrude"],
    ),
    t(
        "FBX",
        "A 3D file format. TerraForge reads only the shape from it and writes models without animation.",
        &["fbx"],
    ),
    t(
        "Field",
        "A variable that belongs to a behaviour and lasts as long as the thing it is on, one for each copy. In C# it is written at the top of the class.",
        &["field", "fields"],
    ),
    t(
        "Field of view",
        "How wide the camera sees, in degrees. A wider lens sees more.",
        &["field of view", "lens"],
    ),
    t(
        "Fill-in",
        "A name in curly brackets in text, such as {Score}, that shows that variable's number while playing.",
        &["fill in", "fill ins"],
    ),
    t(
        "Fixed step",
        "Play runs physics and game rules sixty times a second, always the same length of time, so a game plays the same on a fast or a slow computer.",
        &["fixed step", "fixed steps"],
    ),
    t(
        "Frame time",
        "How long one picture of a game or of TerraForge takes to make, in milliseconds. Under 16.7 ms keeps up with 60 pictures a second.",
        &["frame time"],
    ),
    t(
        "Glow (emission)",
        "Light a surface gives off by itself.",
        &["emission", "glow"],
    ),
    t(
        "glTF (.glb)",
        "An open 3D file format that Unity, Godot, Blender and Unreal read. It keeps skeletons and clips.",
        &["gltf", "glb"],
    ),
    t(
        "Group",
        "A set of things kept together under one name. In Model mode's In the scene list it is a folder of models, objects and sounds that is picked as one; nothing moves with the folder itself. In Menus and HUD it is an element that holds others.",
        &["group", "groups"],
    ),
    t(
        "Handles",
        "The arrows, rings and dot shown on what is picked; drag one to move, turn or resize it.",
        &["handle"],
    ),
    t(
        "Hatching",
        "Drawing shadows with fine lines, as in an ink sketch.",
        &["hatching"],
    ),
    t(
        "Heightmap",
        "A grid of numbers, one height for each point. The terrain is drawn from it.",
        &["heightmap", "height map"],
    ),
    t(
        "HUD",
        "Heads-up display: the score, health and other things shown over the game while playing.",
        &["hud"],
    ),
    t(
        "Input axis",
        "A number from -1 to 1 that keys or the mouse move, like Horizontal for A and D or Mouse X for the mouse. Unity reads one with Input.GetAxis.",
        &["input axis", "input axes"],
    ),
    t("Inset", "Makes a smaller face inside a face.", &["inset"]),
    t(
        "Inspector",
        "The panel on the right that shows the settings for what you are working on.",
        &["inspector"],
    ),
    t(
        "Keyframe",
        "A saved value at one moment on the Timeline. Between keyframes the value changes smoothly.",
        &["keyframe", "key frame"],
    ),
    t(
        "Layout group",
        "A Row, Column or Grid on a game screen that places what is inside it, so nothing has to be lined up by hand.",
        &["layout group", "layout groups"],
    ),
    t(
        "Lerp",
        "Finding a value part way between two others: 0 gives the first, 1 the second, 0.5 halfway. Unity has Lerp for floats, vectors and colours; it makes smooth fades and slides.",
        &["lerp", "lerps"],
    ),
    t(
        "Library",
        "The panel of models you can place in the scene, sorted into folders and tags.",
        &["library"],
    ),
    t(
        "Light bands",
        "A toon look where light falls in a few flat steps instead of a smooth fade.",
        &["light band", "toon"],
    ),
    t(
        "List and array",
        "A variable that holds many values of one type, in order, counted from 0. A List (List<int> in C#) can grow and shrink while playing; an array (int[]) has a fixed number of slots.",
        &["array", "arrays", "lists and arrays", "list or array"],
    ),
    t(
        "Local variable",
        "A variable made inside one chain, like inside a C# method. It exists from its Local variable box to the end of its block (its scope), and is gone when the chain ends.",
        &["local variable", "local variables"],
    ),
    t(
        "Loop cut",
        "Cuts a ring of new edges around a model.",
        &["loop cut"],
    ),
    t(
        "Low-poly",
        "A model built from few faces, for a simple, stylised look.",
        &["low poly"],
    ),
    t(
        "Mask",
        "A grid of numbers from 0 to 1 that says where something applies: 1 where it does, 0 where it doesn't.",
        &["mask", "masks"],
    ),
    t(
        "Mask map",
        "One picture that packs several surface settings together, the way Unity wants them.",
        &["mask map"],
    ),
    t(
        "Material",
        "Everything about how a surface looks: colour, shine and bumps.",
        &["material"],
    ),
    t(
        "Mesh",
        "The surface of a model, made of points, edges and faces.",
        &["mesh"],
    ),
    t(
        "Message",
        "A name one behaviour sends to all the others, so things can tell each other what to do.",
        &["message", "messages"],
    ),
    t(
        "Method",
        "A named set of steps that can be run from many places, like a C# method. It can take values (parameters) and give one back with return. In Logic a Method box starts its chain and a Call box runs it.",
        &["method", "methods", "parameter", "parameters"],
    ),
    t(
        "Mirror",
        "A modifier that builds one half of a model and copies it to the other side.",
        &["mirror"],
    ),
    t(
        "Modifier",
        "A change laid over a model, such as Mirror or Bevel, that changes nothing for good until it is applied.",
        &["modifier"],
    ),
    t(
        "n-gon",
        "A face with more than four corners.",
        &["n gon", "ngon"],
    ),
    t(
        "Node",
        "A box in a graph that does one step. Linked nodes build up a material, a texture or the ground.",
        &["node graph", "node"],
    ),
    t(
        "Noise",
        "Random-looking but smooth bumps made from a pattern number, used to make natural ground and textures.",
        &["noise"],
    ),
    t(
        "Normal map",
        "Bumps stored as colours (flat is blue-purple). Unity uses it as the Normal Map.",
        &["normal map"],
    ),
    t(
        "OBJ",
        "A simple 3D file format that holds only the shape.",
        &["obj"],
    ),
    t(
        "Outline",
        "A drawn line around the edges of shapes, part of a look.",
        &["outline"],
    ),
    t(
        "Paint layer",
        "A ground material painted on the terrain, drawn in a flat colour, a material, a texture or a picture. A splat map stores where each layer is. Drag a layer's name in the Layers list to move it.",
        &["paint layer", "splat map", "splatmap"],
    ),
    t(
        "Parent",
        "The thing another thing is attached to. The attached thing goes where its parent goes and turns as it turns. Unity's transform.parent.",
        &["parent", "parents"],
    ),
    t(
        "Particle",
        "One of the tiny pieces, such as sparks or drops, that make up an effect.",
        &["particle"],
    ),
    t(
        "Performance budget",
        "The most triangles, draw calls, texture memory and plants a device should have to handle, so the game runs smoothly on it.",
        &["performance budget"],
    ),
    t(
        "Physics",
        "Making things fall, roll, bounce and bump into each other as they would in real life.",
        &["physics"],
    ),
    t(
        "Play head",
        "The line on the Timeline that marks the moment you are looking at.",
        &["play head", "playhead"],
    ),
    t(
        "Play mode",
        "Running your scene as a game: walk or fly through it while physics runs. Stopping puts everything back as it was.",
        &["play mode", "playing"],
    ),
    t(
        "Points, edges and faces",
        "A corner, a line between two corners, and a flat piece of surface.",
        &["point edge", "edge", "face"],
    ),
    t(
        "Pose",
        "One position of all a character's bones.",
        &["pose"],
    ),
    t(
        "Preset",
        "A ready-made set of settings to start from.",
        &["preset"],
    ),
    t(
        "Profiler",
        "Shows where the time in each frame goes, part by part, so you can see what makes TerraForge slow.",
        &["profiler"],
    ),
    t(
        "Radian",
        "How C# and Unity measure angles: a full turn is 2 times PI, about 6.28 radians, and half a turn is PI.",
        &["radian", "radians"],
    ),
    t(
        "Ramp",
        "A sculpt brush that makes a straight slope between two clicks.",
        &["ramp"],
    ),
    t(
        "Reference size",
        "The screen size a game's menus are made at, such as 1920 by 1080. On other screens everything grows or shrinks from it.",
        &["reference size"],
    ),
    t(
        "Relief map",
        "A picture of ground seen from above, shaded as if lit from one side so hills and valleys stand out.",
        &["relief map"],
    ),
    t(
        "Rig",
        "The hidden skeleton inside a character that lets it bend. Rigging is the job of adding it.",
        &["rig", "rigging"],
    ),
    t(
        "Rotation",
        "Which way something faces, kept as four numbers (a quaternion). You set it with angles in degrees around X, Y and Z. Terra Forge calls it Rotation; Unity calls it Quaternion.",
        &["rotation", "rotations", "quaternion", "quaternions"],
    ),
    t(
        "Roughness and metallic",
        "Whether a surface is shiny or matte, and whether it is bare metal.",
        &["roughness", "metallic"],
    ),
    t(
        "Scatter",
        "Placing many copies of objects, such as trees and rocks, by painting them on.",
        &["scatter"],
    ),
    t(
        "Seam",
        "An edge where an unwrap cuts the surface open so it can lie flat.",
        &["seam", "unwrap"],
    ),
    t(
        "Shader",
        "The small program the graphics card runs to draw a surface.",
        &["shader"],
    ),
    t(
        "Shared field",
        "A field with one value for every thing its rules are on, not one each, like a count of enemies. Written static in C#.",
        &["shared field", "shared fields", "static"],
    ),
    t(
        "Skeleton",
        "The set of linked bones inside a character.",
        &["skeleton"],
    ),
    t(
        "Skinning",
        "Joining a model to its skeleton so the surface bends with the bones.",
        &["skinning", "skin"],
    ),
    t(
        "Smooth shading",
        "Light makes a surface look rounded. A hard edge is where that rounding stops.",
        &["smooth shading", "hard edge"],
    ),
    t(
        "Sound maker",
        "The part of TerraForge that makes short game sounds, like jumps and pickups, from presets and sliders.",
        &["sound maker"],
    ),
    t(
        "Sound source",
        "A sound placed in the world. It is loudest close by and fades with distance.",
        &["sound source", "placed sound"],
    ),
    t(
        "Sound track",
        "A Timeline track that plays music, voices and sound effects at set times, and puts them in movies.",
        &["sound track"],
    ),
    t(
        "Sprite sheet",
        "The frames of an animation laid out in a grid in one picture, for 2D games.",
        &["sprite sheet"],
    ),
    t(
        "Stencil",
        "A picture that limits paint to where the picture is light.",
        &["stencil"],
    ),
    t(
        "Struct",
        "Your own type made of fields, like an Enemy with a name and health. Setting a struct variable copies it, so changing the copy leaves the original. Written struct in C#.",
        &["struct", "structs"],
    ),
    t(
        "Sway",
        "How plants bend and move in the wind. Gusts are short, stronger pushes.",
        &["sway", "gust"],
    ),
    t(
        "Switch",
        "Picks one of several paths by a value: one case for each value it can match, and default when none match. Written switch in C#.",
        &["switch"],
    ),
    t(
        "Terrace",
        "Ground cut into flat steps with short slopes or cliffs between, like rice fields or mesas.",
        &["terrace", "terraces", "terraced"],
    ),
    t(
        "Terrain graph",
        "Steps linked together that build the ground, such as noise, a mountain shape and erosion, with a picture of each step.",
        &["terrain graph"],
    ),
    t(
        "Texture",
        "A picture that gives a surface its colour or bumps.",
        &["texture"],
    ),
    t(
        "Texture memory",
        "The memory every picture in a scene takes on the graphics card. Phones have the least.",
        &["texture memory"],
    ),
    t(
        "Timeline",
        "A strip of time where you set what happens when.",
        &["timeline"],
    ),
    t(
        "Track",
        "One row on the Timeline for one thing, such as the camera, a character or the weather.",
        &["track"],
    ),
    t(
        "Triangulate",
        "Cuts faces into triangles, the smallest faces there are.",
        &["triangulate", "triangle"],
    ),
    t(
        "Trigger zone",
        "An invisible area that notices when something goes in or out, so a game rule can react, such as opening a door.",
        &["trigger zone"],
    ),
    t(
        "Tweak",
        "A value in a C# script marked [Tweak], which the Inspector shows so it can be changed without editing the script.",
        &["tweak", "tweaks"],
    ),
    t(
        "URP",
        "Unity's Universal Render Pipeline, the Unity setup TerraForge exports to.",
        &["urp"],
    ),
    t(
        "UV map",
        "How a model's surface is laid out flat, so a picture can be wrapped onto it.",
        &["uv map", "uv"],
    ),
    t(
        "Variable",
        "A named number that lasts while playing, such as a score. Boxes with the same name share it.",
        &["variable", "variables"],
    ),
    t(
        "Weather sound",
        "Rain, wind, water, birds and insects that TerraForge plays to match the weather, the time of day and nearby water.",
        &["weather sound"],
    ),
    t(
        "Wetness",
        "How much rain water runs to a spot, from the shape of the ground: valleys are wet, ridges dry.",
        &["wetness"],
    ),
];

/// The most Glossary words a hover note lists.
pub const MOST_IN_A_NOTE: usize = 4;

/// The lower-case words of `text`. Letters and digits make a word; anything
/// else (spaces, hyphens, dots, commas) splits words.
fn words(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .collect()
}

/// Whether `found` is `wanted`, or its plural with "s" or "es".
fn same_word(found: &str, wanted: &str) -> bool {
    found == wanted
        || found
            .strip_prefix(wanted)
            .is_some_and(|rest| rest == "s" || rest == "es")
}

/// Where a spelling first starts in `text_words`, if it is there.
fn first_at(text_words: &[String], spelling: &str) -> Option<usize> {
    let wanted: Vec<&str> = spelling.split(' ').collect();
    if wanted.is_empty() || wanted.len() > text_words.len() {
        return None;
    }
    (0..=text_words.len() - wanted.len()).find(|&start| {
        wanted
            .iter()
            .enumerate()
            .all(|(i, w)| same_word(&text_words[start + i], w))
    })
}

/// The Glossary words in `text`, as indexes into [`GLOSSARY`], in the order
/// they first appear, at most [`MOST_IN_A_NOTE`].
pub fn find_terms(text: &str) -> Vec<usize> {
    let text_words = words(text);
    let mut found: Vec<(usize, usize)> = GLOSSARY
        .iter()
        .enumerate()
        .filter_map(|(i, term)| {
            term.spellings
                .iter()
                .filter_map(|s| first_at(&text_words, s))
                .min()
                .map(|at| (at, i))
        })
        .collect();
    found.sort();
    found
        .into_iter()
        .map(|(_, i)| i)
        .take(MOST_IN_A_NOTE)
        .collect()
}

/// The last line a hover note gets when it uses Glossary words.
pub fn note_line(terms: &[usize]) -> String {
    let names: Vec<String> = terms
        .iter()
        .map(|&i| in_sentence(GLOSSARY[i].word))
        .collect();
    format!("In the Glossary: {} (F1)", names.join(", "))
}

/// A word as written inside a sentence: "Heightmap" becomes "heightmap",
/// but "URP", "FBX" and "Detail levels (LOD)" keep their capitals.
fn in_sentence(word: &str) -> String {
    let mut chars = word.chars();
    match (chars.next(), chars.next()) {
        (Some(first), Some(second)) if second.is_lowercase() => {
            first.to_lowercase().chain(word.chars().skip(1)).collect()
        }
        _ => word.to_string(),
    }
}

/// Whether a term matches a search box: its word or meaning, any case.
pub fn matches_search(term: &Term, search: &str) -> bool {
    let search = search.trim().to_lowercase();
    search.is_empty()
        || term.word.to_lowercase().contains(&search)
        || term.meaning.to_lowercase().contains(&search)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn named(text: &str) -> Vec<&'static str> {
        find_terms(text)
            .into_iter()
            .map(|i| GLOSSARY[i].word)
            .collect()
    }

    #[test]
    fn the_list_is_sorted_and_complete() {
        for pair in GLOSSARY.windows(2) {
            assert!(
                pair[0].word.to_lowercase() < pair[1].word.to_lowercase(),
                "{} should come after {}",
                pair[0].word,
                pair[1].word
            );
        }
        for term in GLOSSARY {
            assert!(!term.meaning.is_empty() && term.meaning.ends_with('.'));
            assert!(!term.spellings.is_empty(), "{} has no spellings", term.word);
            for s in term.spellings {
                assert_eq!(*s, s.to_lowercase(), "{s} should be lower case");
                assert_eq!(words(s).join(" "), *s, "{s} should be plain words");
            }
        }
        // A short list stays quick to read.
        assert!((40..=120).contains(&GLOSSARY.len()));
    }

    #[test]
    fn finds_whole_words_in_any_case() {
        assert_eq!(named("Import a HEIGHTMAP file."), ["Heightmap"]);
        assert!(named("A brushed metal look.").is_empty());
        assert!(named("Rigid and frigid.").is_empty());
    }

    #[test]
    fn allows_plurals() {
        assert_eq!(named("Paint more brushes."), ["Brush"]);
        assert_eq!(named("Two meshes."), ["Mesh"]);
        assert_eq!(named("Add keyframes."), ["Keyframe"]);
    }

    #[test]
    fn matches_phrases_only_as_phrases() {
        assert_eq!(named("Make a loop cut here."), ["Loop cut"]);
        assert!(
            named("Loop the clip; cut it.")
                .iter()
                .all(|w| *w != "Loop cut")
        );
        // A hyphen splits words, so low-poly matches "low poly".
        assert_eq!(named("A low-poly prop."), ["Low-poly"]);
        assert_eq!(named("Points, edges or faces"), ["Points, edges and faces"]);
    }

    #[test]
    fn keeps_order_of_first_use_and_at_most_four() {
        assert_eq!(
            named("Pose the bone of the skeleton, then key the clip and rig the mesh."),
            ["Pose", "Bone", "Skeleton", "Clip"]
        );
    }

    #[test]
    fn note_line_names_the_words() {
        let terms = find_terms("Sculpt the heightmap with a brush.");
        assert_eq!(note_line(&terms), "In the Glossary: heightmap, brush (F1)");
    }

    #[test]
    fn note_line_keeps_capitals_of_short_forms() {
        let terms = find_terms("Make detail levels for URP and tidy the mesh.");
        assert_eq!(
            note_line(&terms),
            "In the Glossary: detail levels (LOD), URP, mesh (F1)"
        );
    }

    #[test]
    fn plain_key_hints_do_not_count_as_keyframes() {
        assert!(named("Move the camera. Key: 1").is_empty());
    }

    #[test]
    fn search_looks_at_word_and_meaning() {
        let heightmap = GLOSSARY.iter().find(|t| t.word == "Heightmap").unwrap();
        assert!(matches_search(heightmap, "HEIGHT"));
        assert!(matches_search(heightmap, "grid of numbers"));
        assert!(matches_search(heightmap, "  "));
        assert!(!matches_search(heightmap, "particle"));
    }

    /// The Unity Companion's window has its own Glossary page (TfGlossary.cs). Every word here
    /// has to be there too, so the two glossaries never drift apart.
    #[test]
    fn the_unity_glossary_has_every_word() {
        let unity =
            include_str!("../../../../unity/com.terraforge.companion/Editor/UI/TfGlossary.cs");
        for term in GLOSSARY {
            let entry = format!("T(\"{}\", ", term.word);
            assert!(
                unity.contains(&entry),
                "{} is missing from the Unity glossary (TfGlossary.cs)",
                term.word
            );
        }
    }
}
