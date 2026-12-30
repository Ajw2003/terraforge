# Play mode

Play runs your scene as a game: walk on it or fly through it while physics runs. Nothing in the
scene changes while playing, and Stop puts the view back where it was. This is stage 2 of the
Play mode design (docs/design/2026-12-19-play-mode-design.md, build step 3).

Source of truth: `crates/tf_play` (the running game, no window or graphics) and
`apps/terraforge/src/play.rs` (the Play button, keys, the strip above the view and drawing).
Change this note with them.

## Playing

1. Pick how you play in the top bar, next to **Play**: **First-person** walks on the ground at a
   person's height; **Third-person** walks as the scene's character with the camera behind it;
   **Free camera** flies through everything.
2. Press **Play**, F5 or Ctrl+P. Play works in every mode. Materials, Effects and Sound have no
   3D view of the scene, so Play shows Scene mode and Stop brings you back. A change waiting for
   Apply (such as a new terrain) is kept first, as one step Ctrl+Z takes back.
3. Click the view to look with the mouse, or hold the right button and drag. Tab frees the mouse.
4. Press **Stop**, F5 or Esc to stop. Your scene is as it was, and nothing that moved while playing goes into History.

| Key | First-person | Third-person | Free camera |
|---|---|---|---|
| W A S D | walk | walk, relative to the camera | fly |
| Space | jump: hold for a full jump, tap for a small one | the same | |
| Shift | run | run | fly faster |
| E / Q | | | fly up / down |
| Mouse | look | turn the camera around the character | look |
| Mouse wheel | | camera nearer or further | |
| Tab | free the mouse | free the mouse | free the mouse |
| F5 or Esc | stop | stop | stop |

## The player

**Player** is the first row of **In the scene** (Model and Scene mode). Pick it, or click it in
the 3D view, to place it with the same handles as any other thing and to change every value it
plays with in the Inspector (`apps/terraforge/src/player.rs`):

- **Plays as**: First-person, Third-person or Free camera, the same choice as next to **Play**.
- **Starts** (First-person): **At the player** walks from where the player stands, facing its way;
  **Where the camera is** walks from below the editing camera, as scenes did before the player had
  a place. Scenes saved before keep Where the camera is. Third-person always starts at the
  player; the free camera always starts at the camera.
- **Body**: height, width, the highest step, the steepest slope, jump height, gravity and weight.
  Third-person makes the body as tall as the character and sizes the rest to match.
- **Movement**: walk speed, running, speeding up, control in the air, the two jump timings and
  turning. In a scene whose player has its rules as boxes these are the public fields of
  **Player movement**, so the Inspector and Logic show the same numbers; otherwise they are the
  built-in walking's.
- **Camera**: eye height, how far behind the third-person camera stays, what it looks at and the
  free camera's speed.
- **Logic**: the player's rules, each with **Open** to see its boxes.

The player's place is the character's place: the character is the player's body, and moving one
moves the other. With no character, the 3D view draws the body as an outline with its eyes and an
arrow the way it faces. All of it is saved in the scene (`player/player.json`) and undoes like
any other change.

Every other thing's Inspector has the same **Logic** part: its rules, their public values to
change right there, **Open** and **Add rules**.

## The walking controller

First-person and Third-person share one controller. In a new scene it is game rules on **The
player** in Logic mode, which you can read and change (docs/LOGIC.md, "The player's own code");
older scenes run the same controller built in until **Show as boxes**:

- Walking speeds up and slows down over about a sixth of a second instead of starting and
  stopping dead, and steers only a little in the air.
- A jump still works for a moment (0.12 s) after walking off a ledge, and a jump pressed just
  before landing happens on landing.
- Letting go of Space while rising makes a lower jump.
- Running, slopes up to 45 degrees, ledges up to 0.3 m and snapping to the ground downhill work
  as before.
- On ground steeper than the walker can climb (45 degrees), the
  player slides down as on ice and can't jump, instead of standing on it. Starting on a steep
  slope no longer leaves the player stuck in the hill.
- Walking into a solid thing, or stepping onto it, counts as touching it: its **When something
  touches this** rules run once, and again after the player has moved away and come back.

## Third-person

You walk as the scene's character (Characters mode), starting where it stands and facing its
way. The body that walks is as tall as the character at its size in the scene, and steps up
ledges in proportion. It turns to face where it walks. The camera stays behind and a little
above, further back for a big character; it pulls in rather than going into a hill or a wall, and
moves back out after. The character's pose and place while playing are play's own: Stop puts it
back where it stood, and nothing in the scene changes.

It plays the character's own clips named Idle (or Breathe or Stand), Walk, Run (or Jog), Jump and
Fall, and makes simple ones for its skeleton where a clip is missing; Notices says which. Walking
and running clips play at the speed the feet move, and the clips fade into each other. A character
with no skeleton glides without moving its legs. With no character in the scene, a practice
person stands in.

To play as a model from another project, such as a game's character: in Characters mode, use
**File > Open a model...** on its .glb or .gltf file, then pick Third-person and press Play. Its
colours come from its colour picture, one colour at each point.

The strip above the view has **Stop**, **Pause** (and **Go on**), **Step** (one sixtieth of a
second while paused) and the speed: **Normal**, **Half** or **Quarter**. Pausing stops the weather
too. Leaving the window pauses play and frees the mouse.

While playing, the menus, the mode buttons and the side panels are locked, so nothing is edited
by mistake. Stop first to change things.

## What takes part

- **The ground**, as you shaped it.
- **Placed objects** set to Solid or Trigger zone in their Physics settings (docs/PHYSICS.md).
  Things set to Pushed by physics fall, roll and get pushed, also by the player walking into
  them; the walker bumps into solid ones.
- **Model-mode models** set to Solid, made from the model as it sits in the world. Ones set to
  Pushed by physics fall, roll and get pushed, and are drawn where play has them; Stop puts them
  back. A model with painted textures is drawn where it stood while it moves.
- **Game rules** from Logic mode (docs/LOGIC.md), on the scene and on things. Things with rules
  take part even when they aren't solid.
- **The character**, as the player in Third-person.
- Not yet: plants, water, phones and Live values.
  They come in the next build steps of the design.

## When something goes wrong

- A thing whose model has no shape physics can use (an empty or flat model) is left out. Play
  starts anyway, the strip names it, and **Show me** stops playing and selects it.
- A thing that falls more than 100 m below the lowest ground is stopped and named once.
- If the view was off the ground when you pressed Play, the walker starts in the middle of it.
- If the computer falls behind, play skips ahead instead of slowing down more and more, and says
  so once in Notices.

## How it works

Physics and the player run at a fixed 60 steps a second (the Glossary's "Fixed step"), at most 5
steps a frame. Drawing runs at the screen's rate and is smoothed between steps. The same input
gives the same game every time. The editor's camera is put back on Stop, and moving objects are
drawn from play's copy, never by changing the placed objects.

## Checked so far

Tests: a ball rolls downhill and a box comes to rest; the walker walks where it looks, turns and
jumps; the free camera flies through things; the same input gives the same positions; a thing
with no shape is left out; a thing that falls off the world is stopped once; a start off the
ground moves to the middle; pause and step; Play takes solid things and leaves walk-through
ones; stopping leaves the scene file byte for byte the same; walking speeds up and slows down
smoothly; a jump works just after leaving a ledge and not half a second later; a jump pressed
just before landing happens; a tapped jump is lower; third-person starts at the character sized
to it, turns to face where it walks, and its camera stays out of a wall; the character is drawn
and animated while playing and put back on Stop; and a stand-in shows with no character.
Pictures of a 3 m knight walking, running and jumping in third person were made with the
renderer on a software graphics driver. Not checked: playing in the app on a real screen, the
mouse lock, and the frame rate on a real graphics card.
