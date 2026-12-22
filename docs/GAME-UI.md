# Game UI: menus, HUD and settings screens

**Menus and HUD** is the 12th mode tab. It makes the screens a game shows: a main menu, a pause
menu, a settings page, a HUD with the score and health, or anything else built from panels,
text, buttons, bars, sliders and toggles. The screens show over the game in Play mode, their
buttons reach the Logic graph and C#, and File > **Export game UI for Godot and Unity** writes
them for both engines.

Design: docs/design/2026-12-19-game-ui-design.md. Code: `crates/tf_ui` (no window code: the
model, layout, scaling, checks, the running UI and the writers) and `apps/terraforge/src/game_ui/`
(the mode, drawing with egui's painter, and Play).

## Making a screen

- **Library region (left):** the game's screens, **Add a ready-made screen** (Main menu, Pause,
  Settings, HUD), **Add a blank screen**, the open screen's elements as a tree, and **Add**
  (Text, Button, Panel, Bar, Slider, Toggle, Row, Column, Grid). New elements go inside the
  picked panel or group, or next to the picked element. **Up**, **Down**, **Put inside**,
  **Take out**, **Duplicate** (Ctrl+D) and **Delete** change the tree; later elements draw on top.
- **Canvas (centre):** the open screen at the shape of the screen picked in **Look at it on**
  (1080p, laptop, Steam Deck, ultra-wide, 4K, an old square screen, a phone on its side or
  upright). Click to pick, drag to move, drag the blue corner to resize; moves snap to 8 px
  (hold Ctrl to place freely). Arrow keys move the picked element 1 px, 10 with Shift. The
  yellow marks show the point it sticks to.
- **Try it** (above the canvas) makes buttons, sliders and toggles work on the canvas and
  writes what each press did. Game rules don't run until Play.
- **Inspector:** the picked element's name and its sections, or the screen's settings and
  **Screen size** when nothing is picked, then **Things to check** as a section of its own.
- **On this screen** lists the elements; a hidden one says "hidden" after its name. The picked
  one has its actions right under it: Hide or Show, Up, Down, Duplicate and Delete, and Put inside
  or Take out when they can work.
- **Add** is in three rows: Show (Text, Bar, Panel), Press (Button, Slider, Toggle) and Line up
  (Row, Column, Grid).

Every change is one undo step, and screens save in the scene file (`ui/screens.json`).

## Where things sit

Each direction, across and down, either **Sticks to** a point of its parent (left, centre or
right; top, middle or bottom) with a distance from it and a size, or **Stretches** between two
points with a gap at each end. The numbers always mean what they say: a score stuck to the top
left 40 px in stays 40 px in on every screen, and its right-hand twin is measured from the right
edge. In the Inspector, **Where it sits** asks this once: a small picture of the screen with nine
squares (click one to stick there), and **Stretch across** and **Stretch down**. Together they
reach the 16 presets (nine points, across the top, middle and bottom, down the left, middle and
right, and fill it all), and each keeps the element where it is on the screen you are looking
at. The numbers under them say what they measure: From the left, From the right, From the
top and so on.

Inside a **Row**, **Column** or **Grid** (a layout group), the group places its children: each
one keeps its size and may **Fill the space** across or down, sharing what is left over. A group
has **Space between**, **Space inside the edge**, where its children sit when there is room, and
**Fit its contents**, which makes it the size of what is in it.

## Screen size

One setting for the whole game. **Grows with the screen** makes everything bigger on big
screens and smaller on small ones from the size the UI is made at (the reference size, 1920 ×
1080 by default); the **Follow width ... Follow height** slider says which side of the screen
to follow, and the middle (the default) mixes both the way Unity's Canvas Scaler with Match 0.5
does. **Same size everywhere** keeps the same pixels on every screen. **Keep clear at the
edges** leaves a margin for TVs and phones with rounded corners.

Players get **Menu and text size** (the value `UiScale`, 0.75 to 1.5) on the ready-made Settings
screen; any slider set to `UiScale` changes it.

## Text

Text is drawn crisp at any size, with no font asset to make. **When text is too long** it can
**Wrap**, **Shrink to fit** (never below **Smallest**) or be **Cut off** with three dots.
**Outline** and **Shadow** keep text readable over the game. A **fill-in** like `Score: {Score}`
shows that variable's number while playing (`{{` shows a brace); a variable nothing has set
shows 0, as in the Logic graph.

## Buttons and values

A button's name is what the rules hear: **When a button is pressed** boxes with that name start,
and C# behaviours get `WhenButtonPressed(string button)`. A button also has its own **When
pressed** actions, which work with no rules at all: **Show screen**, **Hide screen** (empty: this
screen), **Send message**, **Set a value** and **Stop play**. A press counts when the mouse button
comes up over the same button. The screen for Show screen and Hide screen, the message and
the variable are picked from lists; the screen is linked by its fixed id, so it follows a rename
(docs/LOGIC.md, Picked from a list).

Bars, sliders and toggles name a variable, picked from a list of the rules' public number and
yes/no fields, the public fields and `Vars` of C# scripts, the values the screens already name,
and UiScale (**Another name...** for
one the list doesn't know yet). They read the scene's behaviour's public field of
that name first, then any behaviour's, then a C# behaviour's public fields and `Vars`, then
values the screens set themselves. Names match ignoring case, spaces and punctuation, so
"high score" finds the field `highScore`. A slider or toggle writes back into the public fields
of that name (an `int` field drops the fraction, as C#'s cast does), and C# scripts get it on the
next step. A private field can't be read by screens: tick Public on it (docs/LOGIC.md).

## While playing

- Screens ticked **Shown at start** are up when play starts. **Show screen** and **Hide screen**
  boxes (C#: `ShowScreen("Pause")`, `HideScreen("HUD")`) and button actions change what is up.
- A screen that **Pauses the game** holds everything still while it is up and draws on top of
  the others. The arrow keys move between its buttons and Enter or Space presses; under a HUD
  alone the keys belong to the game.
- While a screen with something to press is up, the mouse is free; click the view to look
  again once it is gone. Esc still stops play, as everywhere in Play mode.
- The screens fill the 3D view below the play strip.

## Checks

The Inspector lists what players would trip over: text under 18 px (as on a 1080p screen) on any
preview screen, contrast under 4.5 to 1 (3 to 1 at 24 px and up) with the panel behind, text over
the game with no outline, shadow or panel, buttons smaller than 44 px, elements going off the
edge, buttons that do nothing and that nothing listens for, two buttons of one name on one
screen, actions naming screens that don't exist, fill-ins and bars naming no variable, and no
screen shown at start. Each check leads with a short title ("Score has no variable yet"), then
the full sentence, then **Show me how**, which starts a short walk in the Guide panel: it goes
to each place in turn and outlines what to press (docs/GUIDES.md). For a fill-in with no
variable, that is Logic: Add a behaviour, a Set variable box, its name, a link to When play
starts, and Take me back. The ready-made screens pass every check once the variables they show exist (the HUD shows Score and Health).

![Things to check, opened, with Show me how under each check](game-ui-things-to-check.png)


## Exports

File > **Export game UI for Godot and Unity** writes to `exports/game_ui/`:

- `screens.json`: the screens as saved.
- `godot/`: one Godot 4 Control scene per screen (`.tscn`) and `terraforge_screen.gd`. Godot's
  anchors and offsets work the same way as TerraForge's, so screens keep their shape. Groups
  become `HBoxContainer`, `VBoxContainer` and `GridContainer` (inside a `PanelContainer` when
  they have a fill or padding). The script sends `button_pressed(button_name)`, does the
  buttons' actions, and has `set_value("Score", 10)` for fill-ins and bars. Set the project's
  Stretch Mode to canvas_items as the README says.
- `unity_ui_toolkit/`: one `.uxml` per screen and `screens.uss`, for UI Toolkit with a Panel
  Settings asset set to the same reference size and Match.
- In Unity with the companion package, **TerraForge > Build game UI from screens.json** builds
  a Canvas per screen with a Canvas Scaler (Scale With Screen Size, same reference and Match),
  TextMeshPro text (Auto Size for Shrink to fit), Buttons, Sliders, Toggles, filled bars and
  Horizontal, Vertical and Grid Layout Groups, under a `TerraForge UI` object whose
  `TerraForgeUiEvents` has On Button Pressed, On Message and On Value Set events and `SetValue`.

Not in this round: pictures and icons, other fonts, animation between screens, text boxes the
player types in, drop-down lists, gamepad buttons, name tags in the world, and other languages.
