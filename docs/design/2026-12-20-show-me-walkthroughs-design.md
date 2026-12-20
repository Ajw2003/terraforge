# Design: Show me how walks you through the fix, and a calmer Menus and HUD

Status: approved by the owner on 2026-12-20 (choice 1: the outline always on, and Take me back).
Built; picture 5 shows the Score walk in the app.

Changes while building: a new Set variable box is already called score, so "Name it Score" ticks
by itself (the Health walk still asks you to type). The tag sits under the control's right end
rather than its left, so it doesn't cover the next item in a list. The outline can sit on the
Logic canvas, on the box to link. Things to check shows as a section even with nothing picked.
Pictures: `docs/design/show-me-walkthroughs/`.
Builds on: the guided tutorials (#67, pull request 99, branch `guided-tutorials`). This branch starts
from it, so it can only merge after 99 does.

## 1 What the owner asked

"UI is a bit crowded and Show me doesn't actually show you what it should. A tutorial or hint should
take you to the next place you need to go and walk you through setting it up, which this does not
currently."

The screenshots show Menus and HUD with the HUD's Score text picked and "Things to check: 2": no
variable called Score, and none called Health, each with a Show me button.

Success: from that screen, pressing Show me how takes you to Logic, outlines each thing to press in
turn (Add a behaviour, Set variable, the name box with "Type Score", the two pins to join), ticks each
step as you do it, and brings you back to the HUD with the check gone. No hunting, no reading outside
the app.

## 2 What Show me does today, and why it shows nothing

| Where | Button | What it does now |
|---|---|---|
| Menus and HUD, Things to check (`game_ui/panels.rs`) | Show me | Picks the element the check is about. Nothing else. |
| Logic, Things to fix (`logic_ui.rs`) | Show me | Picks the box. The canvas doesn't move, so a box off screen stays off screen. |
| Play's bottom strip (`play.rs`) | Show me | Stops play and opens the rule or picks the thing. This one works. |
| Every guide (PR 99, `guide/run.rs`) | Show me where | Switches to the step's mode and tool. Nothing on screen points at the control. |

In the owner's case Score is already picked, so Show me changes nothing at all. And the fix isn't in
Menus and HUD anyway: the check wants a Set variable box in Logic. Picking the text can never get you
there.

Two missing pieces, then: Show me needs to know what kind of problem it is (not just which element),
and something on screen has to point at the next control.

## 3 What changes

### 3.1 The outline (picture 1)

While a guide step is current, TerraForge draws a steady outline in the accent colour around the one
control the step needs, with a short tag beside it in words: "Next: Logic", "Next: press this",
"Type Score", "Drag from Then to Go".

- If the control is in another mode, the mode's tab in the top bar is outlined first. That is the
  "take you to the next place" part: the outline walks you there one press at a time.
- When the step begins, the control is scrolled into view once, and a closed list it sits in opens
  (Set variable lives in Variables, which starts closed). It never scrolls again, so it doesn't fight
  you.
- It doesn't move, blink or grow, so Reduce motion has nothing to stop. The tag means the outline
  never relies on colour alone.
- It can't be clicked, so it never blocks what's under it.
- Settings > Guides > "Outline the next thing to press", on by default.

Why: the guide panel already says what to do in words, but the eye still has to find the button.
PR 99 left "arrows drawn over the interface" for later (its section 9); this is that later, kept to
one calm outline.

This works for every guide in PR 99 too, with no change to their words: a step whose sign is "this
mode is open" outlines the mode's tab, and one whose sign is "this tool is picked" outlines the tool
in the Tool shelf. Show me where then switches mode and tool as today, and the outline lands on what
the step says to press.

### 3.2 Show me how: a short walk for each check (pictures 1 and 4)

The button becomes "Show me how". It starts a short walkthrough in the same Guide panel PR 99 built,
with the same ticking steps, Back, Next step and Stop guide. It isn't a second guide system: it's a
guide made for one check, with the names filled in.

For the owner's case, "Give Score a value":

1. Open Logic. Ticks when Logic is open.
2. Add a behaviour. Outline: Add a behaviour on the whole scene. Ticks by itself if the scene
   already has rules open.
3. Add a Set variable box. Outline: Set variable, with Variables opened. Ticks when the open rules
   have one.
4. Name it Score. Outline: the Variable box in the Inspector, tag "Type Score". Ticks when a Set
   variable box is called Score. For a bar (Health) the step adds: set To to the bar's top number,
   100, so it starts full.
5. Link it to When play starts. Outline: the two pins. Ticks when the box is linked.
6. Back to your HUD. Outline: Take me back. It opens Menus and HUD again on the same screen with the
   same element picked. Ticks when you're there and the check has gone.

Every step ticks from what TerraForge can see now, not from History, so a step that's already true
(rules already there) ticks straight away and reads "Done, seen". You never do a step twice.

Picture 4 lists every check and its walk. Most are short: pick the element, open the right section,
outline the one setting ("Over the game with no outline" outlines Outline under What it says). A
check that only shows up on one preview size ("too small on a phone on its side") first switches Look
at it on to that size, so you see the problem before you fix it.

Logic's Show me also picks the box and now scrolls the canvas to it, with the outline on the pin or
name box the issue is about. Play's Show me stays as it is.

Why the same panel: one place for steps, one way they tick, one Back button. A second, smaller
hint system would be one more thing to learn.

### 3.3 A calmer Menus and HUD (pictures 2 and 3)

Inspector:

- **Where it sits asks once.** Today 16 preset buttons (most cut off: "Across the…", "Down the…")
  sit above two rows that set the same thing again (Across: Sticks to / Stretches, Left / Centre /
  Right; Down: the same). The 16 presets are exactly those rows combined. They become one small
  picture of the screen with 9 squares (click one to stick there), two boxes, Stretch across and
  Stretch down, and the numbers. 30 controls become 15, and every label fits.
- **The numbers say what they measure:** "From the left 40 px" instead of "Moved across 40 px". Stick
  to the right and it reads "From the right".
- **Things to check is a section** like the others (purple, the count, a one-line summary such as
  "Score and Health have no variable yet"). Only one section is open at a time, so opening it folds
  Where it sits away instead of piling under it.
- **Each check leads with a short title** ("Score has no variable yet"), then one line on why it
  matters, then its own Show me how on a line of its own. The full sentence from today goes in the
  walk's first step.
- History is the same in every mode, so it is left as it is.

The list on the left:

- No Shown button on every row. A hidden element says "hidden" after its name; Hide joins the picked
  element's actions.
- The picked element's actions (Hide, Up, Down, Duplicate, Delete) sit directly under it with a line
  tying them to it, so it's clear what Delete removes. Put inside and Take out show only when they can
  work.
- Add's nine buttons go in three labelled rows: Show (Text, Bar, Panel), Press (Button, Slider,
  Toggle), Line up (Row, Column, Grid).
- Screens stays as it is, because the Menus and HUD guide from PR 88 names "Add a ready-made screen"
  and its words are kept as written.

Top bar: not changed. It's the same in every mode (docs/UI-RULES.md, "Fixed layout") and four open
pull requests edit it, so changing it belongs in its own decision.

## 4 Code

- `crates/tf_ui/src/check.rs`: `Issue` gains `kind` (no variable, empty value, no outline, low
  contrast, does nothing, same name, no screen, small text, small button, off the edge, nothing at
  start), carrying the name and preview size where it has one. The messages stay word for word.
- `guide/spot.rs` (new): what the outline is on (a mode tab, a tool, or a named control), a
  `.spot(...)` call that a control adds to its response, and the painter. A control that's asked for
  records where it is; the painter draws once at the end of the frame.
- `guide.rs`: `Place` gains an optional spot. `at()` and `with()` keep their meaning, so
  `guide/list.rs` (PR 99's 27 guides) is not edited.
- `guide/fixes.rs` (new): the walks, as guides with `{name}` in their words, filled from the check.
  `RunningGuide` keeps the filled words and where to go back to; old saved notes still load. The
  walks aren't in Help > Guides or the paths.
- `game_ui/panels.rs`: Things to check section, Where it sits picture, the left list, and `.spot`
  on the controls the walks name. `logic_ui.rs`: Show me scrolls to the box, and `.spot` on Add a
  behaviour, the box list and the name box. `layout.rs`: the mode tabs get `.spot` and the painter
  is called; a few lines only, since PRs 95, 97, 98 and 99 all edit it.
- Settings: one switch, "Outline the next thing to press".

## 5 Tests

- A run-through for every walk in picture 4, using PR 99's run-through harness: build the problem,
  press Show me how, do each step by pressing the real buttons, check each step ticked and the check
  is gone at the end.
- For every walk step, the outline finds its control on screen. Rename or move a control without
  fixing the walk and this fails.
- Where it sits: the 9 squares and two boxes reach all 16 presets, and give the same place as today's
  buttons.
- Every check kind has a walk.
- Existing tests stay, including PR 99's guide tests.

## 6 Choices for the owner

1. When to draw the outline: always on the current step (recommended, it's what "take you to the
   next place" means), or only after pressing Show me where.
2. The last step of a walk: you press Take me back (recommended, you might want to stay in Logic and
   keep going), or TerraForge goes back by itself once the check is gone.

## 7 Not in this round

Outlines inside the 3D view, voice-over, and changing the top bar.
