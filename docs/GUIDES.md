# Guides: step-by-step help built into TerraForge

Every job people do in TerraForge has a short guide in the Guide column, a
column of its own along the whole right edge of the window, outside the
Inspector, with a blue edge and a GUIDE bar (`guide/panel.rs`). The code is `apps/terraforge/src/guide.rs` and
the `guide/` folder next to it. The design is
`docs/design/2026-12-19-guided-tutorials-design.md` (issue #67).

## What a user sees

- **Help > Guides** lists every guide in closed sections, one open at a
  time, grouped by what you make: Build a world; Models, textures and
  materials; Characters and animation; Make a game; Looks, effects, sound
  and pictures; Save, check and build your game; and last, Take it to
  another engine.
- **Terra Forge is the engine.** Every guide shows how to do its job inside
  Terra Forge and ends there: saved, played, or built into a game anyone
  can run. Sending work to Unity, Godot, Unreal or USD has guides of its
  own in Take it to another engine, the last group, closed until you open
  it. A test checks that no other guide or path names another engine.
- **Help > What do you want to make?** starts with Look inside a finished
  game (Open Coin hunt, also File > Open an example game): Coin hunt, built
  by `sample_game::coin_hunt` with its boxes tidied, opens as a new scene
  with the guide Look inside a finished game. Then it offers six paths. The first time
  TerraForge opens on a computer (no saved settings yet), it shows by itself.
  A path runs short guides one after another; when one finishes, the next
  starts and the bottom bar says so. "Just look around for now" closes it.
- **A running guide** shows its steps as Done, Done, seen, Now and Next.
  The current step shows what to do and a line that says what TerraForge
  looks for: "TerraForge ticks this when the lakes and rivers change."
- **Steps tick by themselves.** When TerraForge sees a step done, it marks
  it "Done, seen" and opens the next one. Back goes to the step before and
  waits for Next step there, so a step doesn't tick again straight away.
  Next step is always there, for steps TerraForge can't see and to skip.
- **Show me where** goes to the mode and tool the current step uses. It
  never does the step.
- **The outline.** While a step is current, a steady outline in the accent
  colour sits on the one control it needs, with a short tag in words
  ("Next: Logic", "Type Score"). When the control is in another mode the
  mode's tab is outlined first, and when it needs a tool that isn't picked,
  the tool. The control is scrolled into view once when the step begins, and
  a closed list it is in opens (with Reduce motion on, the scroll jumps).
  It never moves or blinks, and it can't be clicked. Settings > Outline the
  next thing to press turns it off.
- **Show me how**, on each of Menus and HUD's Things to check, starts a
  short walk in the same panel, with the check's names filled in. See
  "Show me how walks" below.
- **Open the practice scene**, on guides that have one, starts a new scene
  made ready for the guide. Unsaved changes to the open scene go to its
  autosave first, as File > New scene does.
- In **Characters and Rigging**, the Rigging steps keep the Guide tab, and a
  running guide keeps one line with its current step above them.
- The guide, its step and its path are saved in the "Where you left off"
  note.
- Settings > Guides > One at a time still hides the Next steps.
- In a window narrower than 1760 points the top bar shortens the long tab
  names ("Paint and Scatter" to "Paint"); the guide's words follow, so they
  always name what is on screen. Write the full names in `guide/list.rs`.

## The guides

| Group | Guide | Practice scene |
|---|---|---|
| Build a world | Make a new terrain | |
| | Paint the ground with textures | Hills |
| | Bring in a heightmap | A sample heightmap file |
| | Add a lake and a river | Hills with a dry valley |
| | Set the sky and weather | Hills |
| | Plant a forest | Hills |
| | Fill a world with biomes | Hills with a dry valley |
| | Copy part of the world | Hills |
| Models, textures and materials | Make a game prop | |
| | Get your own model game-ready | |
| | Paint a texture on a model | A cube |
| | Make a texture from boxes | |
| | Make a material | |
| Characters and animation | Rig and animate a character | |
| | Make a short shot | Hills |
| Make a game | Look inside a finished game | Coin hunt, finished |
| | Walk around your world | Hills |
| | Make things fall and roll | Hills |
| | Choose your player | Hills |
| | Make a coin | Hills |
| | Coin 1: notice the player | Hills, a coin and a Coin sound |
| | Coin 2: a sound, then the coin goes | A coin whose rules notice the player |
| | Coin 3: count each coin | A coin that plays its sound, sends Coin and goes |
| | Menu 1: a main menu and a score | A coin that counts |
| | Menu 2: start the score at 0, then play | A coin that counts, a main menu and a HUD |
| | Win 1: a You win and a Time's up screen | Coin hunt so far |
| | Win 2: check the score is 5 | Coin hunt so far, with the two screens |
| | Win 3: show You win, and start a clock | Rules that check the score is 5 |
| | Win 4: lose when the clock ends, then play | You win at five coins, and a 60 second clock |
| | Place more coins | Coin hunt so far |
| | Write a rule in C# | Hills |
| | Get a scene ready for phone games | |
| | Tilt 1: roll a marble by leaning | Phone games, ready |
| | Tilt 2: a goal that says You win | A marble that rolls as you lean |
| | Tilt 3: a wall, a buzz, then play | The marble and a goal that says You win |
| | Twist 1: a needle that turns | Phone games, ready |
| | Twist 2: turn the needle by twisting | A needle that turns every step |
| | Twist 3: a door with four boxes | A needle that turns as you twist |
| | Twist 4: link the door and the twist | The needle, and a door with four boxes |
| | Twist 5: set the secret spot, then play | The needle, and a door with every box linked |
| | Swing 1: a puck that a swing pushes | Phone games, ready |
| | Swing 2: harder swing, higher puck | A puck that a swing pushes up |
| | Swing 3: a bell that says Ding | A puck that flies higher the harder you swing |
| | Point 1: a board and an aim | Phone games, ready |
| | Point 2: keep the aim on the board | A board, and an aim with empty rules |
| | Point 3: move the aim with the pointer | The aim's rules put it at a thing's position |
| | Point 4: up and down too | The aim moves across the board |
| | Point 5: a target that pops | The aim follows the pointer across and up |
| | Point 6: more targets, then play | The aim and one target that pops |
| Looks, effects, sound and pictures | Give the scene a painted look | Hills |
| | Make an effect | |
| | Add sound to a scene | Hills |
| | Make a sound | |
| | Render icons and store pictures | |
| Save, check and build your game | Save, open and get work back | |
| | Let an AI agent help you build | |
| | Check your scene fits a phone | |
| | Play-test and save your game | |
| | Build your game | |
| Take it to another engine | Send your scene to a game engine | Hills |
| | Send terrain to Unity | Hills |
| | Send a model to Unity | A cube |
| | Send textures and materials to Unity | |
| | Send a look and an effect to Unity | Hills |
| | Send a character and a shot to Unity | Hills |
| | Send menus and HUD to Godot and Unity | Hills |

The paths (`guide/paths.rs`): A world to walk around, A small game 1 and 2, Phone
mini games: tilt and twist, Phone mini games: swing and point, Models for a game, A character that moves, Pictures and video. A
path has 2 to 10 guides.

**A small game 1** and **A small game 2** make Coin hunt, fifteen guides in
one scene. Part 1: Make a new terrain, Choose your player, Make a coin, Make
a sound, then Coin 1, 2 and 3 (one window a step, every dot named). Part 2:
Menu 1 and 2, Win 1 to 4, Place more coins, Play-test and
save your game, Build your game. Each coin's rules notice the player, play
the Coin sound, send the message Coin and destroy the coin; the whole
scene's one set of rules starts the score at 0 and a 60 second clock when
Play is pressed, adds 1 for each Coin message, shows You win at 5 and Time's
up when the clock ends. The score lives on the scene's rules, not the coin's,
so every coin adds to one score. `sample_game.rs` builds the same game by
code for the release checks.

**Phone mini games** makes four small games in one empty scene with nothing
but Logic boxes and the Phones shelf (docs/MOTION.md): no ready-made player.
Get a scene ready starts a new scene with flat ground, picks Free camera,
deletes The player's two behaviours (in Free camera, Walk the player would
stop play) and adds a pretend phone. Then: a marble that Add force
(VelocityChange) rolls by Phone tilt into a Goal trigger zone that says You
win; a Needle that Set rotation turns by Phone twist, and a Door that Hide
opens when A is pressed with the twist near 0.5; a Puck that When a phone is
swung throws up (Add force, Strength x 20) into a Bell; and an Aim that Set
position keeps on a Board, placed by Phone pointer through two Lerps, popping
Target trigger zones it touches. Logic can't point the camera yet, so each
game is framed with F before Play: the free camera starts where the view is.
Each of its steps has a Why line too (below).

## Writing a guide

A guide is a `GuideDef` in `guide/list.rs`, added to `ALL`.

- **One job, 3 to 8 steps**, named for what you make ("Plant a forest"),
  not for a tab. A step's `how` is 45 words at most. Use the names on
  screen exactly, in the order you meet them, and say when something can be
  undone. Tests check the lengths.
- **Every step has a `sign`**, the one thing TerraForge can see when it is
  done:
  - `Sign::Mode(Mode::Terrain)`: the mode is open.
  - `Sign::Tool(Tool::Lake)`: the tool is picked.
  - `Sign::Change(Part::Water, "Added Lake")`: a History step made since
    the step began touched that part, and its line contains those words
    (any line when empty). Every change already makes a History line, so
    this needs no new code in the feature.
  - `Sign::Said("Saved the terrain to")`: the bottom bar changed to a line
    that starts with those words. For exports and saves, which have no
    History line.
  - `Sign::Playing`: Play mode runs.
  - `Sign::When("ripples are on the water", |a| ...)`: anything else; the
    words finish "TerraForge ticks this when ...".
  - `Sign::You`: TerraForge can't see it; the user presses Next step. At
    most two of these per guide (a test checks).
  - A step ticks when its **last** action is done, never on its first:
    a step that adds boxes and links them ticks when the links are made
    (`linked` in `guide/list.rs`), and one that opens Edit shape and
    extrudes ticks on Extruded. A done step folds to its name, so a sign
    that fires early hides the rest of the step's words.
- **`place`** says where the step happens, for Show me where and the
  outline: `at(mode)`, `with(mode, tool)`, or `pointing(mode, spot, tag)`
  to outline one control there with a tag. `at` outlines the mode's tab and
  `with` the tool, so most guides need nothing more. A tool step must name a tool of that mode (tested).
  Model mode's Inspector shows Add a shape only with Look around picked, so
  steps that add shapes use `with(Mode::Model, Tool::Look)`.
- **`practice`**: a `Practice` in `guide/practice.rs`, or `None`. Practice
  scenes are made by code, never shipped as files, so they always open in
  the current version.

### The Guide column

While a guide runs, or Help > Guides or What do you want to make? is open,
the guide has its own column at the right edge, 460 points wide to start
(drag its edge, 380 to 800). Top to bottom: the path and a bar for each
step, the guide's title, the step you're on in a blue-edged card (its name,
its words at 17 points, its picture, a numbered line for each thing to do,
its Why line in a box, and how TerraForge ticks it), All steps folded, and
the practice scene. Back, Next step (big and blue), Show me where and Stop
guide sit at the foot and never scroll away. In Characters and Rigging the
column's buttons read Next guide step and Finish guide, since the Rigging
steps in the help panel have their own. Hide guide folds the column to a
strip with the step number; Open guide brings it back. The help panel at
the foot of the left column keeps the Glossary, Keyboard shortcuts, What's
new, Performance, Build and the Rigging steps.

### Real pictures from the editor

Where a guide's run-through marks its acts with `Shot`, the step shows real
pictures in place of the drawn one: first the whole window, small, with the
part each shot comes from outlined and numbered, then one picture for each
thing to do, cut from the real window at the moment the run-through did it,
with the control (or both dots of a link) ringed in gold and numbered like
the line under it. A step with no `Shot` acts is pictured by matching: each
thing its picture lists is shot at the first act after the last match that
works the control of the same name ("New scene" matches "New scene
(Ctrl+N)"). If one can't be matched, such as keys or a drag in the 3D view,
the step keeps its drawn picture. About 184 of the 318 steps have real
pictures. They are made by the app's own drawing on the CPU, the
same as `guide::tests::picture_guide`:

    TF_STEP_PICTURES=1 GUIDE=phone_marble cargo test -p terraforge every_guide_runs_through

writes `apps/terraforge/assets/guide_steps/<guide>/<step>-<n>.jpg` (0 is the
whole window) and rewrites `guide/real.rs`, which builds them into the app.
Run it again after changing a step, a control's name or the layout: the test
`real_pictures_fit_their_steps` fails when a step's real pictures no longer
match the things its picture lists, but it can't see a picture that went
stale in other ways. A step keeps its drawn picture when any of its things
can't be shot: the 3D view draws black on the CPU, so a drag in the 3D view
(Move's arrows) still has a drawn picture. Each picture is about 25 KB.

### A picture on every step

Under the current step's words, the Guide column draws the whole Terra
Forge window for the step (`guide/screen.rs`, from `guide/pictures.rs`): the
menu row, the mode row with the step's mode picked, the Tool shelf with that
mode's real tools, the left column, the 3D view, the Inspector, the Guide
column and the status bar, at the real layout's sizes and the real window's
shape. Each thing to do gets a gold ring with its number at its real place:
the mode tab, the tool, the menu opened on its real list with the item
ringed, a tab of the right column, Play and the list next to it, or a row of
the panel it's in. Beside each ring, in the 3D view, a close-up shows the
control big enough to read (the button with its name, a menu and its item, a
box to tick or type in, a list, a slider, keys), with a dashed line to the
ring. A stroke or click on the ground, a handle's arrow and two Logic boxes
linked by their named dots are drawn in the view itself. Under the picture,
one numbered line for each says what to do and where. Parts the step
doesn't use are plain grey bars, so the eye goes to the gold.

Pressing the picture opens it big over the 3D view, where every word of
the window can be read; Esc or a press closes it.

The menu lists a picture draws are `screen::MENUS`, the items every mode
shows; a test checks each is in layout.rs in the same order, so a renamed
or moved item fails the test. A mode's own File item comes after them.

Every step is written for someone with no experience, from its words and
picture alone: it says where each control is (top bar, Tool shelf, Logic list
or Boxes on the left, the Inspector, the top of the 3D view for Apply), names
the dots a link joins, says when to pick from a list rather than type, and
ends with "Then press Next step" when TerraForge can't see it done.

Each guide's pictures are a list in `pictures()`, one `p!(areas, does)`
for each step. They are drawn by code, never shipped as picture files, so
the layout can change without the pictures going stale, long names are
shortened as the top bar shortens them, and dark and light both work. A
Show me how walk has no list of its own; its steps get a picture made from
their mode and tool. Screen readers hear a picture as "Picture of the
window:" and its numbered lines.

`cargo test -p terraforge guide::tests::picture_guide -- --ignored` draws
the real window with the Guide column on a few steps, and a picture open
big, into `target/guide-*.png`, with no graphics card.

When you add or change a step, change its picture too. Every name a
picture shows (a button, menu item, tool, box, list and choice, slider,
keys) must be in the step's name or words, or the test fails.

### A Why line on a step

`guide/why.rs` gives a guide's steps a "Why:" line, shown under the step's
words: the reason for the step, for people who learn best knowing why. A
guide with Why lines has one for every step, 35 words at most (tested); the
Phone mini games guides have them. Change it with the step.

### The tests

- `guide/tests.rs`: lengths, unique ids, places, at most two `Sign::You`
  steps, paths name real guides, every step has a picture whose names are
  in its words, every picture draws (dark and light, narrow and wide), no
  guide outside Take it to another engine names another engine, an old "where you left off" note still
  loads, and **every mode and every tool is in a guide** (by a step's place
  or sign, or by its name in a step's words). A new mode or tool fails this
  until it has a guide, or a line in `WAITING` with its issue number.
- `guide/runthrough.rs`: **every guide done end to end** by the app tester
  (docs/TESTING.md), in a folder of its own. Each step lists the buttons it
  tells you to press, by their names on screen; the test presses exactly
  those and checks the step ticked. A renamed button or a sign that no
  longer fires fails with the step, what is on screen and what the bottom
  bar said. It also checks Help > Guides starts a guide and a path goes on
  to its next guide, and does **all of A small game 1 and 2 in one scene**, from
  the first guide to the last with no practice scenes, then plays the game
  it made: five coins must win and standing still must run out of time
  (`GUIDE=small_game` runs only that). It does **all of Phone mini games**
  the same way and plays each game with the pretend phone: leaning right
  rolls the marble into the goal, A far from the secret spot leaves the
  door and A at it opens it (`GUIDE=phone_games`), a swing rings the bell,
  and pointing moves the aim and pops a target (`GUIDE=phone_games_2`). Run one guide with
  `GUIDE=lake_and_river cargo test -p terraforge every_guide_runs_through`.
  A new guide needs a run-through (tested).

What the run-throughs do without a window: a click or drag in the 3D view
is done through the same functions the view calls (`stroke_frame`,
`preview_lake`, `scatter_dab`, `place_paste`). On a Logic canvas, the Tilt
guides link boxes the way a person does: a real mouse drag from one dot to
the other (`Link`), a real click on a box's title (`PickBox`), typing in
Search boxes (`Search`) and picking from a list by its name (`Pick`). A dot
off the canvas, or a drag that makes no link, fails the step. Other guides
still link with `graph.connect` until they are rebuilt the same way.

**One window, three things.** Each Tilt step happens in one place (the
Inspector, the left column, the canvas) and asks for at most three things,
each named where it sits: "drag from Then, the dot right of Every step, to
Go, the top dot left of Add force". A game too long for 8 such steps is
split into numbered guides (Tilt 1 to 3, Twist 1 to 5), each with a
practice scene of where the one before left off (`practice::add_model` and
`add_rules` build them). A step whose sign is already true is skipped, so a
step like "open the door's rules" also asks for what the next step needs,
such as Tidy up so every box shows on the canvas. With `TF_STEP_PICTURES=<folder>`, the
run-through saves the real window after each step, drawn by the app's own
code, and a list of what it pressed and the dots it dragged, to ring in a
picture. A few steps need the graphics card, the .NET SDK or a
file you pick, so the run-through presses Next step past them and doesn't
check their sign: testing ripples (the water's outline is made by the 3D
view), painting on a model, changing a texture box's setting, lifting a
model with Move, editing a C# script and playing it, changing a look's
sliders, changing an emitter, adding a sound file (for a placed sound and
for a Sound track), rendering a movie, moving the character with Move, and
building and playing a built game (the Build your game tests and the release
checks do those), and adding Terra Forge to an AI app (Let an AI agent help
you build; the next step's run-through calls the connector's add_object as an
AI app would).

### Show me how walks

`guide/fixes.rs`. Each of Menus and HUD's Things to check has a walk: a
guide with `{name}`, `{element}`, `{screen}`, `{box}` and the like in its
words, filled in from the check when Show me how starts it (`{box}` and
`{group}` come from the Logic box's own words, so a renamed box needs no
change here). Show me how first goes there: the check's screen, its
element picked, the right Inspector section open, and the preview size the
problem shows on. Walk steps use `Sign::When`, which reads the scene as it
is, so a step that is already done ticks straight away. The variable walk
ends with Take me back, which opens Menus and HUD on the same screen with
the same element picked. Walks aren't listed in Help > Guides or the paths,
and aren't kept in "Where you left off", since they are about the scene
open now.

A control a step outlines marks itself with `.spot(Spot::Named("key"))`
(`guide/spot.rs`). The keys: `logic.add_behaviour`,
`logic.add.set_variable`, `logic.box_name`, `logic.link` (the Set variable
box to link, on the canvas), `guide.take_me_back`, `game_ui.target_row`,
`game_ui.screen_row`, `game_ui.shown_at_start`, `game_ui.element_name`,
`game_ui.outline`, `game_ui.text_colour`, `game_ui.text_size`,
`game_ui.size`, `game_ui.height`, `game_ui.where_picture`,
`game_ui.value_name`, `game_ui.add_action`, `game_ui.action_screen`.

`guide/fix_tests.rs` does the Score and Health walk on the ready-made HUD
by pressing exactly what the outline sits on at each step, checks every
check on a screen full of problems starts its walk with its outline found
on screen, and fixes a button that does nothing from the outlined button.
Move or rename an outlined control without its `.spot` and these fail.

### When a feature lands

The terrain graph (#48), performance budgets (#54) and Drop Motion in the
Logic graph are being built in their own branches. Each adds its guide here
when it lands, in the same form; the coverage test asks for it as soon as
the feature adds a mode or a tool. The Menus and HUD guide keeps the words
its author wrote, with signs and a run-through added, and is part of the
"A small game" path.

## Where it doesn't reach

The Unity companion has its own tutorials, in its window and
`unity/com.terraforge.companion/Documentation~/Tutorials.md`. "Send your
scene to a game engine" ends by handing over to them. The engine guide
(`docs/engine/`) is for changing TerraForge's code; the Logic and C# guides
point to it here rather than in the app.
