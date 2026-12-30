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

On Windows the connector works in `Documents\TerraForge`, as the Start menu
shortcut does, so it sees the same materials, models and prefabs as the
editor. Elsewhere it works where it is started, as the editor does.

## The tools so far

| Tool | What it gives the agent |
|---|---|
| `scene_overview` | Everything in the scene: terrain size, the player, models, placed Library objects, sounds, groups, game screens, and the rules (Logic) on each. |
| `get_thing` | One thing in full: position, turn in degrees, size, shown or hidden, its group, physics, and the public values of its rules. |
| `list_library` | The Library's objects and the prefab drawer's prefabs, with their notes. |

Things are named by ids: `model:3`, `object:7`, `sound:2` and `player`.
Groups are `group:4` and prefabs `prefab:2`. Positions are metres, x and z
across the ground and y up. Looking changes nothing and adds nothing to
History.

## How it works

- Messages are JSON-RPC 2.0, one a line, on stdin and stdout (MCP's stdio
  transport). Stdout carries only messages; anything else goes to stderr.
- `apps/terraforge/src/mcp.rs` answers `initialize`, `ping`, `tools/list`
  and `tools/call`. A tool's mistake (a wrong id, say) goes back as text
  with `isError`, so the agent can read it and try again.
- The editor runs with no window: `EditorApp::start`, then `open_scene`,
  the same steps as the editor at start.
- Tools live in `apps/terraforge/src/mcp/`, one file per group (`look.rs`).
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
