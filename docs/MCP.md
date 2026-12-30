# The MCP connector: AI agents working in Terra Forge

MCP is the plug that AI apps (Claude Desktop, Claude Code and others) use to
reach a program. `terraforge --mcp` is Terra Forge's: an AI agent starts it,
and then it can look at a scene and, in later parts, build in it, with the
same code the editor's buttons run. Plan and pictures:
docs/design/2026-12-30-mcp-connector-design.md.

## Add it to your AI app

The connector is the Terra Forge program itself, started with `--mcp` and,
if you like, the scene to open. With no scene it starts a new one.

**Claude Desktop**: Settings > Developer > Edit Config opens
`claude_desktop_config.json`. Add Terra Forge under `mcpServers` (on Windows
the installer puts the program in `%LOCALAPPDATA%\Programs\TerraForge`;
write `\\` for each `\`):

```json
{
  "mcpServers": {
    "terraforge": {
      "command": "C:\\Users\\you\\AppData\\Local\\Programs\\TerraForge\\terraforge.exe",
      "args": ["--mcp", "C:\\Users\\you\\Documents\\TerraForge\\my-game.tfscene"]
    }
  }
}
```

Restart Claude Desktop, and Terra Forge shows in its list of connectors.

**Claude Code**:

```
claude mcp add terraforge -- /path/to/terraforge --mcp /path/to/my-game.tfscene
```

## Watch it work in your open editor

Turn on **Settings > Let AI agents work in this window**. While it is on and
the window is open, `terraforge --mcp` joins that window instead of opening a
file, so you watch each change in the real 3D view. A purple bar says an
agent is working, with **Stop** to cut it off; what it already did stays.
Its changes are in History with a purple **AI** mark, and the status line
says each one, so Ctrl+Z undoes them as it undoes yours. A scene path given
to `--mcp` is not opened then: the agent works in the window's scene.

![The live window](mcp-live.png)

The window listens only on 127.0.0.1, on a port the system picks, and writes
the port and a new random key to `mcp-link.json` in its work folder; the
connector must send that key. So only programs on this computer that can
read the TerraForge folder can join. One agent at a time: a second one that
can't join within a few seconds works on its own copy instead (way B).
Turning the setting off, or closing the window, removes the file.

On Windows the connector works in `Documents\TerraForge`, as the Start menu
shortcut does, so it sees the same materials, models and prefabs as the
editor. Elsewhere it works where it is started, as the editor does.

## The tools so far

| Tool | What it gives the agent |
|---|---|
| `scene_overview` | Everything in the scene: terrain size, the player, models, placed Library objects, sounds, groups, game screens, and the rules (Logic) on each. |
| `get_thing` | One thing in full: position, turn in degrees, size, shown or hidden, its group, physics, and the public values of its rules. |
| `list_library` | The Library's objects and the prefab drawer's prefabs, with their notes. |
| `add_object` | Add a shape (Cube, Cylinder...), a Library object or a prefab copy, on the ground at a spot or in the middle of the view. |
| `change_thing` | Move, turn, size, rename, hide or show a thing, or change its physics. Only what is given changes. |
| `delete_things` | Remove things by id (not the player). |
| `group_things` | Put things in a new group, with a name or a made-up one. |
| `save_prefab` | Save a thing or a group as a prefab in the drawer (a file in `prefabs/`, not an undo step). |
| `shape_terrain` | Raise, lower, flatten or smooth the ground around a spot. |
| `set_sky_and_look` | A ready-made weather, the time of day and a ready-made scene look. |
| `list_boxes` | Search the Add a box list (same rule as the editor's search), with each box's note, where to use it and its pins. |
| `read_logic` | A thing's rules: fields, boxes with their numbers and values, links, Show as C#, and the mistakes Logic finds. |
| `edit_logic` | Add boxes, link pins, set names and values, unlink, remove: all in one step, or nothing if any change can't be made. |
| `set_public_value` | A public field such as the player's walkSpeed, as the Inspector sets it. |
| `check_logic` | The mistakes Logic finds, in plain words, with their boxes. |
| `play_test` | Play for a few seconds with held keys (W A S D, Space, Shift, any key the rules use): where the player went, values the rules changed, screens shown, printed lines, mistakes. The scene is put back, as Stop does. |
| `check_scene` | Menus and HUD's Things to check, and the mistakes Logic finds in every thing's rules. |
| `take_picture` | A picture of the 3D view (a thing, the whole terrain, or the camera's view), given to the agent as an image. Needs a graphics card. |
| `picture_of_editor` | A picture of the window in a mode, drawn on the processor (the 3D view in it is empty), to show where a setting is. |
| `find_guide` | The guides by words, with each step and how to do it, in the Guide panel's words. |
| `explain_word` | A Glossary word in one plain sentence, or every Glossary word. |
| `press_button` | Press any button, tick box or tab by its words, for what no tool does. Never one that reaches files, other programs, the internet or Settings (its words have `...`, save, open, export, build, install, update, quit, exit, settings, start phones or send). |
| `undo`, `redo`, `history` | The editor's own History: Ctrl+Z, Ctrl+Y and the list of steps. |
| `save_scene` | Save to the scene's file or a new `.tfscene` file. The first save over a file keeps it as `name.before-ai.tfscene`. |
| `open_scene`, `new_scene` | Open a `.tfscene` file, or start fresh. Unsaved changes go to autosave first. |

Things are named by ids: `model:3`, `object:7`, `sound:2` and `player`.
Groups are `group:4` and prefabs `prefab:2`. Positions are metres, x and z
across the ground and y up; a spot given as `[x, z]` stands on the ground.
Looking changes nothing and adds nothing to History.

## Logic

`edit_logic` takes a list of changes that run in order:

```json
{ "id": "model:1", "behaviour": "Coin", "summary": "Spin and give a point", "changes": [
  { "add": "Every frame", "as": "tick" },
  { "add": "Turn", "as": "turn", "values": { "Y": 90 } },
  { "link": ["tick", "Then"], "to": ["turn", "Go"] },
  { "add": "Change variable", "as": "add", "name": "Score", "values": { "By": 1 } }
] }
```

A box is its number from `read_logic` or a label given with `as` in the same
call; a pin is its name or number. Naming a variable box declares the field
it uses, as in the editor. New boxes go in a row below the others (a new
behaviour is tidied up). The edit is worked out on a copy first, so a wrong
title, pin or value changes nothing. Things, lists, enums and structs can't
be typed as values yet: link a box that gives one.

## Play and pictures

`play_test` starts play the way the Play button does (`begin_play_with`),
runs the game's own steps at 60 a second with the held keys as both the
player's movement and the rules' key presses, shows and hides screens as
the rules ask, then stops play, which puts the scene back. Rules with C#
scripts need .NET and the editor, so `play_test` says so instead.

Pictures come back as MCP image content (PNG), so the agent sees them.
`take_picture` finds a graphics card once (`wgpu`, no window) and draws
with the same uploads the 3D view uses (`EditorApp::upload_scene`) and the
offscreen renderer that Render images uses; the editor's camera is put back
afterwards. On a computer with no graphics card it says so.
`picture_of_editor` draws the whole window with egui on the processor
(`scene_groups::picture::render_rgb`), so the 3D view in it is empty. Give
`save_to` (a `.png` file) to keep either picture as a file.

## The manual, the guides and pressing buttons

Every page in `docs/` whose name is in capitals is built into the program
(`learn::DOCS`; a test fails when a new page isn't listed) and offered as an
MCP resource, `terraforge://docs/LOGIC.md` and so on, so an agent can read
the manual wherever Terra Forge is installed. `find_guide` and
`explain_word` give the guides and the Glossary, so an agent teaches with
the words the owner sees on screen. The guide **Let an AI agent help you
build** (in Save, check and build your game) walks through setting this up.

`press_button` runs the window's own frames with no window (as the app
tester does), finds the control by the words egui gives screen readers, and
clicks it. The press is one History step named `AI: Pressed ...`. If it
starts play, play is stopped again (play_test is for playing), and Settings
are closed again if a press opened them.

## Undo and saving

Every tool that changes the scene is **one** History step named
`AI: ...`, however many steps the editor code behind it records
(`History::join_since` joins them; `mcp::as_one_step` wraps a tool). So one
Ctrl+Z, or the `undo` tool, takes back a whole tool call. Nothing reaches
the scene file until `save_scene`. The first time the connector saves over a
file in a run, the file as it was is copied to `name.before-ai.tfscene`
beside it, so what the owner made is never lost; later saves in the same run
leave that copy alone. Only `.tfscene` files can be saved or opened.

## How it works

- Messages are JSON-RPC 2.0, one a line, on stdin and stdout (MCP's stdio
  transport). Stdout carries only messages; anything else goes to stderr.
- `apps/terraforge/src/mcp.rs` answers `initialize`, `ping`, `tools/list`
  and `tools/call`. A tool's mistake (a wrong id, say) goes back as text
  with `isError`, so the agent can read it and try again.
- The editor runs with no window: `EditorApp::start`, then `open_scene`,
  the same steps as the editor at start.
- Tools live in `apps/terraforge/src/mcp/`, one file per group (`look.rs`, `build.rs`, `world.rs`, `logic.rs`, `play.rs`, `files.rs`), `learn.rs`, and `live.rs` for the link to an open window.
  A tool is a name, a note the agent reads (written like a hover note),
  a JSON Schema for its arguments and a function on `EditorApp`.
- Tests in `mcp/tests.rs` are a pretend AI app: real MCP messages in,
  replies and the scene checked.

## Add a tool

1. Add a `Tool` to its group's `TOOLS` in `apps/terraforge/src/mcp/`.
2. Call the `EditorApp` function a button calls; never change the scene a
   way the editor can't.
3. A tool that changes the scene pushes one History step, so one Ctrl+Z
   takes it back.
4. Add a test in `mcp/tests.rs` that calls it with `tools/call`.
