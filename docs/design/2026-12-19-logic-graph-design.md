# Design: the Logic graph and C# scripting
Date: 2026-12-19. Mode: standard. Size: full. Status: approved by the owner on 2026-12-19. Nothing is built.

Builds on: `2026-12-19-play-mode-design.md` (Play mode, physics, lessons). The logic graph runs inside Play mode, and Play mode's players are logic graphs, so the graph is how play is tweaked.

## 1 Intent
Write game rules two ways, with one set of words: link boxes in a Logic graph, or write C#. "When the player enters the cave, turn on the fog and play the cave clip" is the same rule in both. Anyone can start with the graph, see the same rule as C#, and move to C# when they want, guided by built-in lessons, so nobody has to search for outdated tutorials.

Success: a new user follows the lessons to make a door that opens when the player walks up to it, first as a graph, then as a C# script, and both work in Play mode.

## 2 Goals, non-goals, anti-goals
Goals:
- **Behaviours**: a thing in the scene (an object, a model, the character, the player, or the scene itself) can have behaviours. Each behaviour is either a Logic graph or a C# script. A thing can have several.
- **One vocabulary**: graph nodes and C# methods use the same names for events, actions and values, from one list in `tf_logic`. A lesson or Glossary word means the same in both.
- **Logic graph editor** in a new Logic mode, on the existing graph canvas (`apps/terraforge/src/graph_view.rs`) and graph model (`crates/tf_graph`).
- **Show as C#**: any graph can be shown as the C# that does the same, read-only, so the graph teaches C#. Copy it into a new C# script with one press.
- **C# scripts** that hot-reload when saved, with values marked `[Tweak]` shown in the Inspector and as Live values while playing.
- **Graph and C# together**: C# methods marked `[Action]` appear as graph nodes; graph variables can be read from C#.
- **Seeing what happened**: while playing, nodes that just ran are outlined, values show on links, and play can pause on a node (a stop point). C# errors name the file and line in plain words.
- Built-in lesson tracks for both (section 8).

Non-goals (this round):
- A full code editor with suggestions. Terra Forge has a simple built-in editor; for suggestions it opens VS Code or Rider with a ready project (section 6).
- Exporting logic to Unity or Godot (later, section 10).
- Visual scripting of shaders or animation state machines (issue #59).

Anti-goals (worse even if it works):
- Graph and C# drifting into two different sets of words.
- Running C# from a scene someone else made without asking first.
- A graph that can freeze the editor (an endless loop).
- Error messages in engine jargon, or that point nowhere.
- C# being required: the graph works with nothing installed.

## 3 Constraints
- `tf_graph` keeps links acyclic ("Links never make a loop", `crates/tf_graph/src/lib.rs`). Repeating is done by nodes, not by links looping back.
- The code rule: only `apps/terraforge` knows about UI. The graph runtime goes in a crate with no UI.
- C# needs a .NET runtime. A Rust app can host it with the `netcorehost` crate (MIT), which loads .NET through its hosting API and calls C# methods marked `[UnmanagedCallersOnly]` through function pointers.
- Reloading C# without restarting uses a collectible `AssemblyLoadContext`. Unloading is cooperative: anything that still holds a script's object, type or thread keeps the old code alive, so the host must drop every reference first.
- Terra Forge's download should stay small (README: "Fast and light. Starts in seconds, no multi-gigabyte install.").
- Lessons build on `apps/terraforge/src/guide.rs` and the Lessons view from the Play mode design.

## 4 Approaches for C#
A. Host .NET 10 inside Terra Forge with `netcorehost`, compile scripts with the Roslyn compiler inside the host, load each build into a collectible load context. Gains: real C#, fast reload, familiar to Unity users; Unity plans to move its own scripting to the same CoreCLR runtime in Unity 6.8. Costs: needs the .NET runtime on the computer; the host is the most delicate code in the app.
B. Compile with the `dotnet` command line, run scripts in a separate process and talk over a pipe. Gains: a crash in a script can't take Terra Forge down. Costs: slower calls every step, more lag, harder to debug.
C. Another language that runs inside Rust (Lua, Rhai, or C# compiled to WebAssembly). Gains: small and safe. Costs: not C#, or C# with many features missing.

Recommended: A, with a safety net from B's idea: scripts run on the play thread with a time limit per step, and an unhandled exception pauses play instead of closing the app. C# is an optional add-on: the first time someone adds a C# script, a lesson walks them through installing the free .NET 10 SDK (from Microsoft, the user installs it themselves), and Terra Forge checks it is found. Nothing changes for people who only use graphs.

## 5 The logic graph
### Nodes, in plain words
- **Events** (start a chain): When play starts, Every step, When a key is pressed or released, When something enters or leaves a zone, When something touches this, When a timer ends, When a message arrives, When a value changes.
- **Actions** (do something): Move, Turn, Push, Set position, Show or hide, Make or remove a thing (from the Library), Play a clip, Set weather, Set time of day, Change the look, Send a message, Start a timer, Set a value, Show text in the bottom strip (until the HUD issue lands), Stop play.
- **Flow**: If, Choose (one of several), Repeat (a number of times), For each (thing in a list), Wait (seconds, or until something happens), Do one at a time (a sequence).
- **Values**: numbers, yes or no, text, positions, directions, things, lists; maths, compare, random, distance, direction to, nearest thing with a tag, ray cast ("what is in front").
- **Variables**: named values on the behaviour (shown in the Inspector, tweakable while playing) or on the scene (shared by all behaviours).
- Pins and links are coloured by kind with a shape as well (never colour alone): flow links are thick with an arrow, value links are thin.

### Running
- New crate `crates/tf_logic`: the node list (the one vocabulary), checking a graph, turning it into a short list of steps, and running those steps against `tf_play`'s `PlayWorld`. No UI.
- Each event chain runs to its end or to a Wait. Wait keeps its place and carries on later, so timed sequences need no state machines.
- Loops are only Repeat and For each, with a limit of 10,000 turns per step by default; going over pauses play and points to the node. An endless loop can't freeze the editor.
- Messages let behaviours talk: "Send message Open to things tagged Door".
- Errors (a missing thing, a wrong value) pause play, outline the node, and say what happened in the bottom bar with Show me.

### Players are graphs
- The four players from the Play mode design ship as graph presets in the Library: Free camera, First-person walker, Third-person character, Motion control. Duplicating one and changing it is how play is tweaked (for example a walker with double jump). Their speeds and heights are variables, so they show as Live values.

### Built for any kind of game
The graph is not tied to one game. Alongside the basic nodes, it ships ready-made systems that most games need, each a small group of nodes with its own variables and lesson:
- **Score and goals**: points per player, high scores, win and lose conditions.
- **Turns and rounds**: whose turn it is, round timers, a results screen hook (for party and board games).
- **Health and damage**: health, lives, being hit, coming back at a checkpoint.
- **Checkpoints and spawn points**: where players start and come back.
- **Items**: pick up, carry, count and use things (keys, coins, tools).
- **Saved progress**: keep values between play sessions (later, between game launches).
- **Cameras**: follow, orbit, fixed, split screen per player, and cuts from Timeline shots.
- **Multiplayer**: players joining and leaving, who owns what, shared values (see the motion and multiplayer design).

Game templates start a new game from a working example built only from these nodes, so every template is also a lesson: a platformer, a top-down adventure, a puzzle room with switches and doors, a tilt-to-steer racer, a turn-based party game, and a motion game where phones swing, tilt and point. Templates are examples to change, not modes the game is locked into.

### Editor
- A new mode tab, Logic, after Animate. The layout stays the same: Tool shelf (node groups and search), canvas in the centre, Inspector for the selected node or behaviour, bottom bar for what the mouse does.
- Add nodes by search, by right-clicking a pin (only nodes that fit are shown), or by dragging from the Library of node groups.
- Comment boxes and groups, tidy layout (`tf_graph::auto_arrange`), undo for every change, copy and paste between graphs.
- Show as C# opens a side panel with the matching C#, line by line next to the nodes it came from.

## 6 C# scripting
### What a script looks like
```csharp
using TerraForge;

public class Door : Behaviour
{
    [Tweak] public float openHeight = 3f;   // shown in the Inspector and as a Live value
    [Tweak] public float speed = 1.5f;

    bool open;

    void WhenSomethingEnters(Thing other)    // same name as the graph event
    {
        if (other.HasTag("Player")) open = true;
    }

    void EveryStep(float seconds)
    {
        float target = open ? openHeight : 0f;
        Position = Position.WithY(MoveTowards(Position.Y, target, speed * seconds));
    }

    [Action] public void Close() => open = false;   // appears as a graph node
}
```
- Method and type names come from the one vocabulary list, written in C# style (`WhenSomethingEnters`, `EveryStep`, `Thing`, `Position`). A "Coming from Unity" page maps Unity names to these (for example `Update` to `EveryStep`, `OnTriggerEnter` to `WhenSomethingEnters`).
- Open choice for the owner: use Unity's own method names (`Start`, `Update`, `OnTriggerEnter`) instead, so Unity habits carry over directly. This design proposes Terra Forge's plain names plus the mapping page, so graph and C# share one set of words.

### How it runs
- `apps/terraforge` loads .NET with `netcorehost` the first time a scene with C# plays, and loads `TerraForge.Scripting.dll`, a small host assembly shipped with Terra Forge (MIT, in `scripting/` in the repo).
- The host compiles the scene's scripts with Roslyn into one assembly in a new collectible load context. Calls cross between Rust and C# through two tables of function pointers: Rust calls the host's `[UnmanagedCallersOnly]` entry points (start, step, event, stop); C# calls Rust for every action and value (position, ray cast, send message). Things are passed as ids, never as pointers.
- Saving a script while stopped rebuilds it on the next Play. Saving while playing pauses, rebuilds, carries `[Tweak]` values and other fields across where names and types match, and carries on. If old code can't be unloaded, the host says so and the change applies on the next Play.
- Compile errors show in the bottom bar and the script's panel with file, line and a plain explanation of the most common errors (for example "A name isn't known here: did you mean Position?"), with the compiler's own words underneath.

### Editing
- A simple built-in editor with colouring, line numbers, and errors marked on their line.
- Open in VS Code or Rider: Terra Forge writes a small project file next to the scripts that references `TerraForge.Scripting.dll`, so those editors give full suggestions and checks.

### Safety
- C# can do anything a program can. Opening a scene with C# scripts that was not made on this computer asks once, in the Inspector rather than a pop-up, before any script runs: "This scene has 3 C# scripts. They can do anything a program on your computer can. Run them?" Graphs never need asking, because they can only use Terra Forge's own actions.

## 7 Graph and C# together
- `[Action]` methods become nodes in a "From scripts" group, with their parameters as pins.
- C# reads and sets graph variables by name (`Vars["coins"]`), and sends and receives the same messages.
- Show as C# turns graphs into C# that uses the same API, so a graph can become a script. Turning C# into a graph is not planned.

## 8 Built-in lessons
Using the Lessons view from the Play mode design (self-checking steps, Show me, practice scenes). Each lesson is 3 to 6 steps.

Logic graph track:
1. Your first rule: when play starts, show "Hello" in the bottom strip. Checks: the node exists, play shows the text.
2. A door that opens: a trigger zone, When something enters, Move the door. Checks: the door moved in play.
3. Values you can tune: make the door's height a variable, tune it while playing, Keep it.
4. Timers and waiting: the door closes 3 seconds later.
5. Talking between things: a lever sends Open to the door.
6. Change how you play: duplicate the First-person walker and give it a double jump.

C# track:
1. Set up C#: install the .NET 10 SDK (steps shown, the user runs the installer), and Terra Forge checks it is found.
2. Same door, in C#: press Show as C# on the lesson-2 graph, copy it into a script, play.
3. Tweak values: add `[Tweak]` and see it in the Inspector.
4. Fix a mistake: the lesson breaks a line on purpose; the user reads the error and fixes it.
5. Your own node: add an `[Action]` method and use it from a graph.
6. Open in VS Code for suggestions.

A "Coming from Unity" lesson maps components, Update, triggers and the Inspector to Terra Forge's words.

## 9 Saving
- Graphs save in the scene file as a new `logic/` section; C# scripts as text files in a `scripts/` folder next to the scene, so they work with Git and any editor. The scene keeps which behaviours each thing has.
- Old scene files load with no behaviours.

## 10 Later (not this design)
- Export logic: graphs to C# MonoBehaviours for Unity and to GDScript for Godot, and to glTF's interactivity extension (KHR_interactivity, a behaviour-graph format submitted to Khronos for ratification in July 2026), which is close to this graph's model.
- C# in standalone game builds, once the standalone player exists.
- Suggestions inside the built-in editor through a language server.

## 11 Docs to change
- New docs/LOGIC.md and docs/CSHARP.md; the Glossary gains behaviour, event, action, variable, message, trigger zone; Keyboard shortcuts gain Logic mode's keys; docs/UI-RULES.md lists the tenth mode tab; docs/DESIGN.md gains `tf_logic` and the `scripting/` host; CHANGELOG.md.

## 12 Build steps
1. `tf_logic`: the vocabulary list, graph checking, step lists, running against a test `PlayWorld`, Wait, loop limits, messages. Tests headless.
2. Logic mode editor on the graph canvas, behaviours in the Inspector, saving.
3. The four players remade as graph presets; Live values for variables.
4. Seeing what happened: run outlines, values on links, stop points, errors with Show me.
5. Show as C#.
6. C# host: `netcorehost`, `TerraForge.Scripting.dll`, Roslyn compile, load context, function tables, `[Tweak]`, `[Action]`, reload, errors, the safety ask.
7. Built-in editor and Open in VS Code.
8. Both lesson tracks and the Coming from Unity lesson.

## 13 Done tests
- The door graph and the door C# script give the same door position at every step for the same input.
- A Repeat over the limit pauses play and names the node; the editor stays responsive.
- Wait carries on after the right number of fixed steps.
- Every name in the vocabulary list has a node and a C# member, and a Glossary entry (a test reads all three lists).
- Show as C# output compiles and behaves like its graph for each lesson graph.
- Saving a script while playing keeps `[Tweak]` values; after 20 reloads the old load contexts have all unloaded (checked through weak references).
- A script that throws pauses play with the file and line; the editor keeps running.
- A scene from elsewhere with scripts doesn't run them until the user says yes.
- With no .NET installed, graphs work and adding a C# script starts the setup lesson.

## 14 Decided by the owner (2026-12-19)
1. C# names: Terra Forge's plain names (`EveryStep`, `WhenSomethingEnters`) with a Coming from Unity page.
2. Logic is its own mode tab, after Animate.
