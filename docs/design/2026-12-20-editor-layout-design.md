# Editor layout like Unity and Unreal

Approved by Aj on 20 December 2026 ("Build all 9") from the visual proposal page.

## Why

In Logic, one right-hand column stacked the guide, the behaviour's name, Fields, Methods, Enums,
Structs and Controls, the picked box's fields, Show as C#, Phones and History. Things to fix and
the guide changed height above the box's fields, so fields moved while you clicked, and names
changed letter by letter. Aj edited the wrong field several times.

## What Unity and Unreal do (sources read)

- Unreal's level editor: Outliner top right, Details panel below it for the selected actor, with a
  lock (dev.epicgames.com, "Unreal Editor interface").
- Unreal's Blueprint editor: My Blueprint lists graphs, functions, variables and dispatchers, each
  with its own add button; the Details panel is context-sensitive, showing only what fits the
  selection. Nodes are placed by right-click search, by dragging off a pin for a filtered list, or
  by dragging a variable in for Get or Set ("Placing nodes").
- Unity's Shader Graph and Visual Scripting: a Blackboard for properties/variables and a Graph
  Inspector driven by the selection, each toggled from the toolbar; a right-click fuzzy finder.
- Unity's Inspector can be locked to one item. `DelayedTextField` only takes a value on Enter or
  focus loss. Undo History is its own window. Layouts are saved and reset from a Layout menu.

## The nine changes

1. Logic in three columns: Logic list and Boxes tabs on the left, canvas, Inspector on the right.
2. The Inspector shows one thing under a header naming it; nothing picked shows the behaviour.
3. Add boxes on the canvas: right-click, Space, drag a link into empty space, drop a field.
4. Things to fix is a strip under the canvas.
5. Typed names commit on Enter or click away, Esc cancels; Lock keeps the Inspector on a box.
6. The help slot (Guide and friends) sits at the foot of the left column in every mode; its
   buttons stay put and the current step scrolls into view.
7. History: Edit > Undo history and a History tab beside the Inspector. Phones: a tab beside the
   Inspector (Window > Phones), with a Phones button beside Stop while playing. (An arrow beside
   Undo and a Phones menu by Play were tried first, but crowded the top bar.)
8. Same pattern in every mode: Scene list holds everything with a search; Material slot on
   objects and the character; Materials, Terrain graph and Menus and HUD use the same header.
9. Window menu (show or hide regions) and Layout menu (presets, Save my layout, Reset).

## Not done

- Free docking and dragging tabs between regions. Regions keep their places (UI-RULES); tabs
  exist inside the left and right columns.
- Dragging a material from a list onto an object in the 3D view. The Material slot is a list.
- Adding nodes by right-click search in Materials and the Terrain graph (their node shelf stays).
