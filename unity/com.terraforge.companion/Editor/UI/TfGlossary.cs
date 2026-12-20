using System.Collections.Generic;

namespace TerraForge.EditorTools
{
    /// <summary>
    /// The Glossary page (F1): key words in plain language. The first part is TerraForge's own
    /// Glossary (apps/terraforge/src/help/glossary.rs), copied word for word so the app and Unity
    /// say the same thing; a Rust test checks that every word of the app is here. The words that
    /// only matter in Unity are marked Unity.
    /// </summary>
    public static class TfGlossary
    {
        public struct Term
        {
            public string word;
            public string meaning;
            public bool unityOnly;
        }

        static Term T(string word, string meaning, bool unityOnly = false) => new Term { word = word, meaning = meaning, unityOnly = unityOnly };

        /// <summary>Every word, in alphabetical order.</summary>
        public static readonly IReadOnlyList<Term> Words = new[]
        {
            T("Action", "A box in a Logic graph that makes something happen, such as Move or Show text."),
            T("Ambient occlusion", "Darkening where light hardly reaches, such as the gaps between bricks."),
            T("Asset", "A file in the Project window, such as a model, a picture or a material.", true),
            T("Audio Source", "The Unity part of an object that plays a sound, and sets how it fades with distance.", true),
            T("Anchor", "The point of the screen or its parent that a menu, score or button sticks to, so it stays in its corner on every screen size."),
            T("Autosave", "A copy of the scene TerraForge keeps every few minutes while there are changes, so little is lost if it closes."),
            T("Base colour", "The colour of a surface with no light or shadow on it."),
            T("Behaviour", "A set of game rules on a thing or on the whole scene: a Logic graph or a C# script."),
            T("Bevel", "Rounds or cuts off edges, with a width and a number of steps."),
            T("Biome", "A kind of place, such as a lake shore or a pine slope, with its own plants, objects and ground paint."),
            T("Biome rule", "One line of a biome: what it places (plants, objects or paint), how much, and where."),
            T("Bone", "One stiff part of a skeleton that moves the part of the model around it."),
            T("Brush", "A circle you drag over the scene that changes what is under it."),
            T("C# types", "What a value holds, by its C# name: int (a whole number), float (a number with a point, Unity's usual number), double (a float with more digits), bool (true or false), string (text) and char (one letter)."),
            T("Camera cut", "A jump from one camera to another at a moment in the shot."),
            T("Cast", "Turning a value into another type on purpose, such as (int)2.9, which gives 2. C# needs one where a value could lose something, so Logic has Convert boxes for it."),
            T("Clip", "A recorded animation, such as a walk, that can be played on a character."),
            T("Collision shape", "The simple shape (a box, ball or capsule, or the model itself) that stands in for a thing when other things bump into it."),
            T("Colour space", "How Unity mixes colours. TerraForge needs Linear, so colours match the app.", true),
            T("Constant", "A field that never changes while playing (C# const), such as a speed you only tune by hand."),
            T("Depth texture", "A picture of how far away everything is, which URP makes so water can see the ground under it.", true),
            T("Detail levels (LOD)", "Simpler copies of a model that a game draws when the model is small on screen."),
            T("Distance from water", "How far a spot is from the nearest lake or river, in metres."),
            T("Draw call", "One request from a game to the graphics card to draw something. Each one costs the processor time, so a phone manages far fewer than a PC."),
            T("Easing", "How a value speeds up or slows down between two keyframes, such as a smooth start."),
            T("Emitter", "The part of an effect that makes one kind of particle."),
            T("Enum", "A type with a set of named values, like Weapon with Sword, Bow and Wand. A variable of that type holds one of them. Written enum in C#."),
            T("Erosion", "Wearing the ground down the way rain and crumbling rock do."),
            T("Event", "Something that happens while playing, such as a key being pressed. A When box starts its chain on it."),
            T("Extrude", "Pulls faces, edges or points out, making new sides."),
            T("FBX", "A 3D file format. TerraForge reads only the shape from it and writes models without animation."),
            T("Field", "A variable that belongs to a behaviour and lasts as long as the thing it is on, one for each copy. In C# it is written at the top of the class."),
            T("Field of view", "How wide the camera sees, in degrees. A wider lens sees more."),
            T("Fill-in", "A name in curly brackets in text, such as {Score}, that shows that variable's number while playing."),
            T("Fixed step", "Play runs physics and game rules sixty times a second, always the same length of time, so a game plays the same on a fast or a slow computer."),
            T("Frame time", "How long one picture of a game or of TerraForge takes to make, in milliseconds. Under 16.7 ms keeps up with 60 pictures a second."),
            T("Glow (emission)", "Light a surface gives off by itself."),
            T("glTF (.glb)", "An open 3D file format that Unity, Godot, Blender and Unreal read. It keeps skeletons and clips."),
            T("Group", "A set of things kept together under one name. In TerraForge's In the scene list it is a folder of models, objects and sounds; exports keep it as a parent object."),
            T("Handles", "The arrows, rings and dot shown on what is picked; drag one to move, turn or resize it."),
            T("Hatching", "Drawing shadows with fine lines, as in an ink sketch."),
            T("Heightmap", "A grid of numbers, one height for each point. The terrain is drawn from it."),
            T("Hierarchy", "Unity's window that lists every object in the open scene.", true),
            T("Input axis", "A number from -1 to 1 that keys or the mouse move, like Horizontal for A and D or Mouse X for the mouse. Unity reads one with Input.GetAxis."),
            T("Inset", "Makes a smaller face inside a face."),
            T("HUD", "Heads-up display: the score, health and other things shown over the game while playing."),
            T("Inspector", "Unity's window that shows the settings of what you have selected. In TerraForge it is the panel on the right."),
            T("Keyframe", "A saved value at one moment on the Timeline. Between keyframes the value changes smoothly."),
            T("Layout group", "A Row, Column or Grid on a game screen that places what is inside it, so nothing has to be lined up by hand."),
            T("Lerp", "Finding a value part way between two others: 0 gives the first, 1 the second, 0.5 halfway. Unity has Lerp for floats, vectors and colours; it makes smooth fades and slides."),
            T("Library", "The panel of models you can place in the scene, sorted into folders and tags."),
            T("Light bands", "A toon look where light falls in a few flat steps instead of a smooth fade."),
            T("List and array", "A variable that holds many values of one type, in order, counted from 0. A List (List<int> in C#) can grow and shrink while playing; an array (int[]) has a fixed number of slots."),
            T("Local variable", "A variable made inside one chain, like inside a C# method. It exists from its Local variable box to the end of its block (its scope), and is gone when the chain ends."),
            T("Loop cut", "Cuts a ring of new edges around a model."),
            T("Low-poly", "A model built from few faces, for a simple, stylised look."),
            T("Mask", "A grid of numbers from 0 to 1 that says where something applies: 1 where it does, 0 where it doesn't."),
            T("Mask map", "One picture that packs several surface settings together, the way Unity wants them."),
            T("Material", "Everything about how a surface looks: colour, shine and bumps."),
            T("Mesh", "The surface of a model, made of points, edges and faces."),
            T("Message", "A name one behaviour sends to all the others, so things can tell each other what to do."),
            T("Method", "A named set of steps that can be run from many places, like a C# method. It can take values (parameters) and give one back with return. In Logic a Method box starts its chain and a Call box runs it."),
            T("Mirror", "A modifier that builds one half of a model and copies it to the other side."),
            T("Modifier", "A change laid over a model, such as Mirror or Bevel, that changes nothing for good until it is applied."),
            T("n-gon", "A face with more than four corners."),
            T("Node", "A box in a graph that does one step. Linked nodes build up a material, a texture or the ground."),
            T("Noise", "Random-looking but smooth bumps made from a pattern number, used to make natural ground and textures."),
            T("Normal map", "Bumps stored as colours (flat is blue-purple). Unity uses it as the Normal Map."),
            T("OBJ", "A simple 3D file format that holds only the shape."),
            T("Outline", "A drawn line around the edges of shapes, part of a look."),
            T("Package", "An add-on for a Unity project, added with the Package Manager (Window > Package Manager).", true),
            T("Paint layer", "A ground material painted on the terrain. A splat map stores where each layer is."),
            T("Parent", "The thing another thing is attached to. The attached thing goes where its parent goes and turns as it turns. Unity's transform.parent."),
            T("Particle", "One of the tiny pieces, such as sparks or drops, that make up an effect."),
            T("Performance budget", "The most triangles, draw calls, texture memory and plants a device should have to handle, so the game runs smoothly on it."),
            T("Physics", "Making things fall, roll, bounce and bump into each other as they would in real life."),
            T("Play head", "The line on the Timeline that marks the moment you are looking at."),
            T("Play mode", "Running your scene as a game: walk or fly through it while physics runs. Stopping puts everything back as it was."),
            T("Points, edges and faces", "A corner, a line between two corners, and a flat piece of surface."),
            T("Pose", "One position of all a character's bones."),
            T("Prefab", "A saved object, with its parts and settings, that can be placed many times in Unity scenes.", true),
            T("Preset", "A ready-made set of settings to start from."),
            T("Profiler", "Shows where the time in each frame goes, part by part, so you can see what makes TerraForge slow."),
            T("Radian", "How C# and Unity measure angles: a full turn is 2 times PI, about 6.28 radians, and half a turn is PI."),
            T("Ramp", "A sculpt brush that makes a straight slope between two clicks."),
            T("Reference size", "The screen size a game's menus are made at, such as 1920 by 1080. On other screens everything grows or shrinks from it."),
            T("Relief map", "A picture of ground seen from above, shaded as if lit from one side so hills and valleys stand out."),
            T("Renderer feature", "An extra drawing step added to URP's renderer, such as the TerraForge Look feature.", true),
            T("Rig", "The hidden skeleton inside a character that lets it bend. Rigging is the job of adding it."),
            T("Rotation", "Which way something faces, kept as four numbers (a quaternion). You set it with angles in degrees around X, Y and Z. Terra Forge calls it Rotation; Unity calls it Quaternion."),
            T("Roughness and metallic", "Whether a surface is shiny or matte, and whether it is bare metal."),
            T("Scatter", "Placing many copies of objects, such as trees and rocks, by painting them on."),
            T("Scene view", "Unity's window where you look around the scene and work on it with the mouse.", true),
            T("Seam", "An edge where an unwrap cuts the surface open so it can lie flat."),
            T("Shader", "The small program the graphics card runs to draw a surface."),
            T("Shared field", "A field with one value for every thing its rules are on, not one each, like a count of enemies. Written static in C#."),
            T("Skeleton", "The set of linked bones inside a character."),
            T("Skinning", "Joining a model to its skeleton so the surface bends with the bones."),
            T("Smooth shading", "Light makes a surface look rounded. A hard edge is where that rounding stops."),
            T("Sound maker", "The part of TerraForge that makes short game sounds, like jumps and pickups, from presets and sliders."),
            T("Sound source", "A sound placed in the world. It is loudest close by and fades with distance."),
            T("Sound track", "A Timeline track that plays music, voices and sound effects at set times, and puts them in movies."),
            T("Sprite sheet", "The frames of an animation laid out in a grid in one picture, for 2D games."),
            T("Stencil", "A picture that limits paint to where the picture is light."),
            T("Struct", "Your own type made of fields, like an Enemy with a name and health. Setting a struct variable copies it, so changing the copy leaves the original. Written struct in C#."),
            T("Sway", "How plants bend and move in the wind. Gusts are short, stronger pushes."),
            T("Terrain tile", "One square piece of Unity terrain. A big terrain is made of tiles that join without seams, like TerraForge's chunks.", true),
            T("Switch", "Picks one of several paths by a value: one case for each value it can match, and default when none match. Written switch in C#."),
            T("Terrace", "Ground cut into flat steps with short slopes or cliffs between, like rice fields or mesas."),
            T("Terrain graph", "Steps linked together that build the ground, such as noise, a mountain shape and erosion, with a picture of each step."),
            T("Texture", "A picture that gives a surface its colour or bumps."),
            T("Texture memory", "The memory every picture in a scene takes on the graphics card. Phones have the least."),
            T("Timeline", "A strip of time where you set what happens when."),
            T("Track", "One row on the Timeline for one thing, such as the camera, a character or the weather."),
            T("Triangulate", "Cuts faces into triangles, the smallest faces there are."),
            T("Trigger zone", "An invisible area that notices when something goes in or out, so a game rule can react, such as opening a door."),
            T("Tweak", "A value in a C# script marked [Tweak], which the Inspector shows so it can be changed without editing the script."),
            T("URP", "Unity's Universal Render Pipeline, the Unity setup TerraForge exports to."),
            T("UV map", "How a model's surface is laid out flat, so a picture can be wrapped onto it."),
            T("Variable", "A named number that lasts while playing, such as a score. Boxes with the same name share it."),
            T("Weather sound", "Rain, wind, water, birds and insects that TerraForge plays to match the weather, the time of day and nearby water."),
            T("Wetness", "How much rain water runs to a spot, from the shape of the ground: valleys are wet, ridges dry."),
        };

        /// <summary>Words whose name or meaning holds the search text, any case.</summary>
        public static IEnumerable<Term> Find(string search)
        {
            search = (search ?? "").Trim();
            foreach (var t in Words)
                if (search.Length == 0
                    || t.word.IndexOf(search, System.StringComparison.OrdinalIgnoreCase) >= 0
                    || t.meaning.IndexOf(search, System.StringComparison.OrdinalIgnoreCase) >= 0)
                    yield return t;
        }
    }
}
