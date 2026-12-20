# Guides that teach building inside Terra Forge

Ask (Eden, 2026-12-20): the guides should show how to do everything inside Terra Forge, with no
mention of other engines. Terra Forge is its own engine now, so the guides teach building in it.
The Unity and other engine guides stay, in a separate part, since those exports work. "Build a
small game" should show everything you need to do.

Status: Eden picked 1a with a Destroy box added, and 2b (build a standalone player first: docs/design/2026-12-20-build-your-game-design.md). Waiting for the okay on that design. Nothing is built yet.

## 1. What the guides do today (main at 0e673d3, 28 guides, 5 paths)

### Guides that name another engine

| Guide | Where |
|---|---|
| Make a new terrain | Result ("a heightmap that Unity can read"), step 4 Export for Unity |
| Bring in a heightmap | Step 5 Export for Unity |
| Make a game prop | Result (".fbx that Unity opens"), step 6 Export for Unity, "drag into Unity's Assets" |
| Get your own model game-ready | Result, step 5 Send it to Unity |
| Paint a texture on a model | Result, step 5 Save it for Unity |
| Make a texture from boxes | Result, step 5 ("Export for Unity there") |
| Make a material | Result, step 5 Save it for Unity |
| Rig and animate a character | Step 6 ("Export character for Unity") |
| Make a short shot | Result, step 6 Export for Unity |
| Make a main menu and a HUD | Step 6 Export game UI for Godot and Unity |
| Give the scene a painted look | Result, step 5 Save it for Unity |
| Make an effect | Result, step 4 Save it for Unity |
| Send your scene to a game engine | The whole guide (Blender, Godot, Unreal, USD, Unity) |
| Paths: A small game, Models for a game | Both end with Send your scene to a game engine |
| The group "Files and game engines" | Its name |

15 of 28 guides, 2 of 5 paths and 1 group name.

### Guides that skip steps a game needs

- **Make a coin that adds to a score**: the coin never goes away, so walking back into it scores
  again. It has no coin shape or colour, and one step crams in adding the shape and its physics.
- **Make a main menu and a HUD**: Keep the score doesn't say where Set variable is or that the
  boxes need linking, and the score isn't reset when Play on the menu is pressed.
- **Make a sound**: ends with a placed sound that plays all the time, not when something happens.
- **Rig and animate a character**: never plays as the character.
- **The "A small game" path**: no step to pick a player, one coin only, no win or lose, no sound,
  Make things fall and roll isn't part of the game, and it ends by leaving Terra Forge.

### Gaps in Terra Forge itself that the small game runs into

- Logic has no box to **hide a thing** (Unity's `SetActive(false)`) or to **play a sound**. A
  picked-up coin can't vanish or make a noise. See choice 1.
- Terra Forge **can't build a game that runs on its own** (an .exe). Play mode is the game for
  now; the play mode design keeps `tf_play` free of editor code so a standalone player can come
  later, and issue 55 covers uploading to Steam and itch.io. See choice 2.
- Effects can't be put into the scene or Play yet. Make an effect ends at Save effect, which is
  true today; placing effects in the scene would be its own feature.

## 2. The new layout

![Help > Guides today and after](guides-in-terra-forge/1-guide-list.png)

- Every main guide ends inside Terra Forge: Save the scene, Play it, use it in the world or keep
  the file in Terra Forge's own format. The "for Unity" words come out of results and steps.
- "Play and game rules" becomes **Make a game** and holds the small game's guides in order.
- "Files and game engines" becomes **Save and check your game** (Save, open and get work back;
  Check your scene fits a phone).
- A new group, **Take it to another engine**, is listed last under a line, closed until you open
  it. It holds Send your scene to a game engine and six new short guides made from the export
  steps taken out of the main guides: Send terrain to Unity; Send a model to Unity; Send textures
  and materials to Unity; Send a look and an effect to Unity; Send a character and a shot to Unity;
  Send menus and HUD to Godot and Unity. No path uses them, and the first-run picker never shows
  them.
- docs/GUIDES.md gets a rule: a main guide never names another engine and ends in Terra Forge; a
  test checks every guide outside the engine group for "Unity", "Godot", "Unreal", "Blender" and
  "USD".

Why a separate section and not deleting them: the exports work, and people with a Unity or Godot
project still need them. Keeping them under their own heading, closed and last, means a new
person learning Terra Forge never meets them unless they look.

### Each main guide's new ending

| Guide | Today it ends with | After |
|---|---|---|
| Make a new terrain | Export for Unity | Save the scene |
| Bring in a heightmap | Export for Unity | Walk on it (Play) |
| Make a game prop | Check and export (.fbx) | Check it for problems; it is already in your world |
| Get your own model game-ready | Send it to Unity | Place it in the world (Scatter objects) |
| Paint a texture on a model | Save it for Unity | Save the scene (painting is kept in it) |
| Make a texture from boxes | Use it (+ Unity line) | Use it (Unity line removed) |
| Make a material | Save it for Unity | Use it on something (4 steps) |
| Rig and animate a character | Make a clip (+ Unity line) | Make a clip, then Third-person Play walks as it |
| Make a short shot | Export for Unity | Render the movie (5 steps) |
| Make a main menu and a HUD | Export it | Play it (and it joins the small game path) |
| Give the scene a painted look | Save it for Unity | See it while you play |
| Make an effect | Save it for Unity | Save the effect (.tfx.json) |

## 3. Build a small game, every step

![Build a small game, guide by guide](guides-in-terra-forge/2-small-game-path.png)

Help > What do you want to make? > **A small game** runs 10 guides, 46 steps. You end with Coin
hunt: walk your world as your character and find 5 coins before a 60 second clock runs out, with
a main menu, a score, a pickup sound, a win screen and a lose screen.

1. **Make the ground** (Make a new terrain, changed): Go to Terrain mode; Start flat or with
   hills; Shape the ground; Save the scene as Coin hunt.
2. **Choose your player** (new): Pick Third-person next to Play; Bring in a character (Practice
   person, or your own); Move it to where the game starts (Model mode, Character in the scene
   list, Move); Walk around, then stop.
3. **Make a coin** (new): Add a cylinder; Squash it into a coin (Resize); Make it gold (a
   material slot); Name it Coin; Let the player pass through (Physics > Trigger zone).
4. **Make a pickup sound** (Make a sound, changed): Pick the Pickup preset; Change two sliders;
   Vary it; Save it to the Library as Coin.
5. **Make the coin count** (rewritten from Make a coin that adds to a score): Give the coin rules;
   Notice the player (When something enters, If, Is the player, linked); Play the Coin sound;
   Tell the scene, then go (Send message Coin, then Destroy); Count coins in the scene (The whole
   scene: When a message arrives Coin, then Change variable Score by 1); Try it. As built: the
   score lives on the whole scene's one set of rules, so every coin adds to one score; a Score
   field on the coin would give each coin a score of its own.
6. **Make a main menu and a HUD** (changed): Add the Main menu and HUD screens; Name your game;
   Look at it on other screens; Start the score at 0 (in the scene's same rules: When a button is
   pressed, Play, then Set variable Score to 0, linked); Play it from the menu.
7. **Win and lose** (new): Make the win and lose screens (a new ready-made Message screen, added
   twice and named You win and Time's up); Win at 5 coins (in the scene's rules, after Change
   variable: If, Score Is at least 5, Show screen You win); Start a 60 second clock (after Set
   variable on the Play button: Start timer Clock, 60); Lose when the clock ends (When a timer
   ends Clock, Show screen Time's up); Try both.
8. **Place more coins** (new): Pick the coin; Duplicate it (copies keep their look, physics and
   rules); Spread them out until there are five; Check all five count.
9. **Play-test and save your game** (new): Check Logic's Things to fix is empty; Play it start to
   end; Check it runs smoothly (Performance); Save the scene.
10. **Build your game** (new, from choice 2b): Open File > Build your game; Name it and pick an
    icon; Read Before you build; Press Build game; Play the built game.

Why a path of short guides instead of one long guide: each still fits the panel without
scrolling, ticks itself, and can be done again alone later. The path line says "guide 5 of 9",
so you always know how far along the whole game you are. The coin's win check goes in before the
copies (guide 7 before 8), so every copy has it.

Walk around your world, Make things fall and roll and Write a rule in C# stay in Make a game as
guides of their own; they aren't steps the coin game needs.

## 4. Choices (answered)

Eden (2026-12-20): **1a, plus a Destroy box** that removes the thing and frees it from memory, and **2b**.
The four boxes, named like the rest of Logic with their C# beside them:

- **Destroy** (a Thing, This thing by default; C# `Destroy(gameObject)`): the thing leaves the
  running game for good. Its physics body, its rules and its timers are dropped and it is no
  longer drawn. Stop brings it back, because play never changes the scene. The coin uses this.
- **Hide** and **Show** (C# `SetActive(false)` / `SetActive(true)`): the thing stops being drawn,
  bumping and triggering, and can come back. For things that return, such as a door.
- **Play a sound** (a Library sound by name; C# `PlaySound("Coin")`), at the thing's place when
  it has one.

The options as they were put:


1. **Coins that vanish and make a sound.** Logic can't hide a thing or play a sound today.
   - a. *(suggested)* Add three small Logic boxes in this change: **Hide** and **Show** (a Thing,
     This thing by default; C# `SetActive(false)` / `SetActive(true)`) and **Play a sound** (a
     Library sound by name; C# `PlaySound("Coin")`). A hidden thing isn't drawn, doesn't bump or
     trigger, and Stop puts it back. With Show as C# and the .NET parity test like every box.
     Why: a coin that stays and scores again isn't a working game, and these are the Unity calls
     people expect.
   - b. Teach a work-around with today's boxes: Set position moves the coin under the ground, and
     no sound. Works now, but the guide would teach a trick.
2. **How the small game ends**, since Terra Forge can't make a game that runs without it yet.
   - a. *(suggested)* End with Save the scene and playing it in Terra Forge. The last step's words
     say a game file that runs on its own comes later. Why: everything in the path works today
     and is tested; a standalone player is a big feature of its own (play mode design section 8,
     issue 55).
   - b. Design and build a standalone player first, and end the path with "Build your game".
     Much bigger, and holds up the guides.

## 5. How it gets checked

- Every guide, the new ones included, gets a run-through in `guide/runthrough.rs` that presses
  exactly the buttons its steps name and checks each step ticks. The small game path gets one
  test that runs all 9 guides one after another on one scene and then plays it: walk into each
  coin, Score reaches 5, You win shows; and a second play where the clock runs out shows Time's
  up.
- New test: no guide outside Take it to another engine names Unity, Godot, Unreal, Blender or USD.
- New boxes (choice 1a): tests in `tf_logic` and the C# parity test.
- Run the app and go through A small game end to end, with screenshots for the PR.
- docs/GUIDES.md, docs/LOGIC.md (choice 1a), the Glossary and CHANGELOG.md updated.

Other work in flight: none touching guides. Logic's C# types (PRs 103, 104, 106, 108) merged
into main before this plan; the guide words use main's box names.

## 6. A picture on every step (Eden, 2026-12-20)

![Step pictures in the guide panel](guides-in-terra-forge/5-step-pictures.png)

Eden asked for visuals on every tutorial, like the custom joint marker pictures. Each guide step
gets a picture under its words in the guide panel: a small map of the Terra Forge window with the
place to look lit in blue, and a close-up of what to do there (the button with its name on screen,
boxes to link, a stroke over the ground) with the mouse and the action in gold.

The pictures are drawn by code from a short description on each step (where, which control, what
to do, and a small scene sketch), not shipped as picture files. Why: the button names in a
picture come from the same words as the step, so a renamed button changes both, and a test can
check that every step has a picture and that the control it names is in the step's words. Screen
shots would go out of date with every change to the layout and would be too small to read in the
panel. docs/GUIDES.md gets the picture rules, and a test draws every step's picture.
