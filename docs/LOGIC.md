# Logic mode: game rules

Game rules are made by linking boxes: when something happens, do something. A **behaviour** is
one Logic graph on a thing (every copy of a Library object, or a model) or on the whole scene.
The rules run in Play mode (docs/PLAY-MODE.md). Every box has the same name in C#, and **Show
as C#** writes any behaviour as the matching C#, so the graph also teaches C#.

This is build steps 1, 2 and 5 of the Logic graph design (docs/design/2026-12-19-logic-graph-design.md).
C# scripts that run beside the graphs are in docs/CSHARP.md.

Source of truth: `crates/tf_logic` (the words, checking, running and Show as C#) and
`apps/terraforge/src/logic_ui.rs` (Logic mode). Change this note with them.

## Making rules

1. Open **Logic**, the last mode tab.
2. On the left, pick what the rules are on: **The whole scene**, **Every** one of a Library object
   placed in the scene, or a **Model**. Rules on a Library object run on each copy, and "This thing"
   means that copy.
3. Press **Add a behaviour**. It starts with a **When play starts** box.
4. Click a box in **Add a box** to put it on the canvas, then drag from a pin to a pin to link
   them. Thick white pins are **What happens next**: link a box's **Then** to the next box's
   **Go**. The other pins carry values, coloured and named by kind.
5. Click a box to change it in the Inspector: its name (a key, message, timer or variable) and the
   values of pins with nothing linked to them.
6. Press **Play** (F5) to try the rules. Stop puts everything back.

**Things to fix** in the Inspector lists links between pins of different kinds, boxes with no
name, and boxes that nothing starts, each with **Show me**.

## The boxes

| Group | Boxes |
|---|---|
| When | When play starts, Every step, When a key is pressed, When a key is let go, When something enters, When something leaves, When something touches this, When a timer ends, When a message arrives, When a button is pressed |
| Do | Move, Set position, Push, Show text, Send message, Show screen, Hide screen, Start timer, Stop play |
| Decide and wait | If, Repeat, Wait |
| Values | Number, Yes or no, Text, Position, This thing, The player, Position of, Distance, Is the player, Add, Take away, Times, Divide, Is more than, Is less than, Is the same as, Not, And, Or, Random number, Seconds played |
| Variables | Variable, Set variable, Change variable |
| Phones | When a phone joins, leaves, is swung, is shaken, throws; When a phone button is pressed or let go; Buzz phone, Recentre phone; Phone tilt, twist, turn, pointer, swing speed, stick, button held; Is a phone joined, Phones joined. Phones join through Drop Motion: docs/MOTION.md |

Every box's hover note says what it does and its C# name. The list, with pins, is
`crates/tf_logic/src/vocab.rs`.

- **When something enters / leaves** work on things set to **Trigger zone** in their Physics
  settings. **When something touches this** works on solid things, and fires when the player walks
  into the thing or steps onto it.
- **Move** and **Set position** work on any thing; set it to **Moved by logic** for smooth bumps.
  **Push** works on things set to **Pushed by physics**.
- **Wait** waits, then carries on; other chains keep running meanwhile.
- **Send message** reaches every behaviour on the next step.
- **When a button is pressed** starts when the player presses the button with that name on a
  screen from Menus and HUD; **Show screen** and **Hide screen** show and hide screens by name.
  A screen's fill-ins, bars and sliders read and set variables by name. See docs/GAME-UI.md.
- **Variables** are numbers, one set for each copy a behaviour runs on. A new one starts at 0.

## While playing

- Rules run sixty times a second, before physics, in a fixed order, so the same input gives the
  same game.
- **Show text** shows its text in the strip above the view for 4 seconds.
- A mistake (moving nobody, pushing something physics doesn't move, a value used outside its
  chain) pauses play and says which box. **Show me** stops play and opens the rules at the box;
  **Go on** carries on.
- More than 10,000 boxes or repeat turns in one step pauses play too, so a Repeat that is far too
  big can't freeze the editor.

## Show as C#

Open **Show as C#** in the Inspector. Each event becomes a method with the box's C# name
(`WhenPlayStarts`, `EveryStep`, `WhenSomethingEnters(Thing other)`), named events become `if`
checks on the name, If becomes `if`, Repeat becomes `for`, Wait becomes `await Wait(...)` in an
`async` method, and variables are `Vars["name"]`. Lines from the picked box are bold. **Copy the
C#** puts it on the clipboard, and **Turn into a C# script** replaces the boxes with the same
rules in C# (docs/CSHARP.md); Ctrl+Z turns it back.

## Saving

Behaviours save in the scene file's `logic` section as `behaviours.json`. Old scene files open
with no behaviours. Every change is one step in History.

## Checked so far

Tests: Hello when play starts; a door that opens when the player walks into its zone; Wait
carries on after the right number of steps; Repeat and Change variable; a Repeat over the limit
pauses play and names the box; timers, keys and Seconds played; an event's value used outside its
chain; every box has a title, C# name and help; the same rules give the same game; Show as C# for
a door and for values, ifs and repeats; adding rules is one undoable step; rules run in Play and
leave the scene as it was; and behaviours come back from a saved scene. Not checked: the canvas
on screen.
