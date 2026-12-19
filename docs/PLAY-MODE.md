# Play mode

Play runs your scene as a game: walk on it or fly through it while physics runs. Nothing in the
scene changes while playing, and Stop puts the view back where it was. This is stage 2 of the
Play mode design (docs/design/2026-12-19-play-mode-design.md, build step 3).

Source of truth: `crates/tf_play` (the running game, no window or graphics) and
`apps/terraforge/src/play.rs` (the Play button, keys, the strip above the view and drawing).
Change this note with them.

## Playing

1. Pick how you play in the top bar, next to **Play**: **First-person** walks on the ground at a
   person's height; **Free camera** flies through everything.
2. Press **Play**, F5 or Ctrl+P. Play works in every mode that shows the world in the 3D view
   (not Materials, Effects or Sound).
3. Click the view to look with the mouse, or hold the right button and drag. Tab frees the mouse.
4. Press **Stop**, F5 or Esc to stop. Your scene is as it was, and nothing goes into History.

| Key | First-person | Free camera |
|---|---|---|
| W A S D | walk | fly |
| Space | jump | |
| Shift | run | fly faster |
| E / Q | | fly up / down |
| Mouse | look | look |
| Tab | free the mouse | free the mouse |
| F5 or Esc | stop | stop |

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
- Not yet: plants, water, the character (Third-person play), phones and Live values.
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
ones; and stopping leaves the scene file byte for byte the same. Not checked: playing on screen,
the mouse lock, and the frame rate on a real graphics card.
