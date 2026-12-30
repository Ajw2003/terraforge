# The MCP connector (design)

Asked for by the owner on 2026-12-29: "lets build an mcp connector so your
Ai agent can work in it too", as part of making Terra Forge the easiest
engine to learn. The owner chose the three suggested picks on 2026-12-30.

![How it connects](mcp-connector/1-how-it-connects.png)

1. **One program, two ways in.** `terraforge --mcp` is the editor started
   with one more word. Way A joins the editor window that is open, so the
   owner watches the work. Way B opens the scene file itself with no window
   (works with the editor closed, and on a cloud computer, so every tool
   can be tested there). **Picked: both**, B first, then A; the connector
   joins an open editor when there is one and falls back to B.
2. **Tools run the editor's own code** (`EditorApp`), so an agent can do
   nothing the editor can't, and every change can be undone the same way.

![The tools](mcp-connector/2-tools.png)

3. **28 tools in six groups**: Look, Build, Logic, Play and check, History
   and files, Learn. Short plain names, and notes written like hover notes.

![Undo and safety](mcp-connector/3-undo-and-safety.png)

4. **Undo is the History the editor has.** Each tool call that changes the
   scene is one step, marked AI. In the live editor a purple bar says an
   agent is connected, with Stop.
5. **Saving: picked "replace with a backup".** The agent's save writes the
   scene file after keeping the old one as `name.before-ai.tfscene`.
6. **Press any button: picked "include".** A `press_button` tool reaches
   panels that have no tool yet, by the button's words (the app tester
   already finds every control this way).
7. **Not possible by design:** closing the editor, deleting files on the
   computer, changing Settings, building or sending a game, the internet.
8. **The live link** listens only on 127.0.0.1 and needs a key the editor
   writes in its own folder.

![An example](mcp-connector/4-example.png)

![Build order](mcp-connector/5-build-order.png)

Build order: six slices, one pull request each. Slice 1 (this one): the
stdio connector with no window and the Look tools.
