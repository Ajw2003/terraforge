# Logic mode: game rules

Game rules are made by linking boxes: when something happens, do something. A **behaviour** is
one Logic graph on a thing (every copy of a Library object, or a model) or on the whole scene.
The rules run in Play mode (docs/PLAY-MODE.md). Every box has the same name in C#, and **Show
as C#** writes any behaviour as the matching C#, so the graph also teaches C#.

This is build steps 1, 2 and 5 of the Logic graph design (docs/design/2026-12-19-logic-graph-design.md).
C# scripts that run beside the graphs are in docs/CSHARP.md.

Source of truth: `crates/tf_logic` (the words, types and scope, checking, running and Show as
C#) and `apps/terraforge/src/logic_ui.rs` with `logic_ui/` (Logic mode). Change this note with
them. Types, fields and local variables follow docs/design/2026-12-20-logic-types-design.md.

## Making rules

The left column has two tabs. **Logic list** holds what the rules are on, its behaviours, and
the open behaviour's **Fields**, **Methods**, **Enums**, **Structs** and **Controls**, each with
**Add**; pick one to change it in the Inspector (like Unreal's My Blueprint panel). **Boxes** holds
every box by group, with a search. The Inspector on the right only ever shows the one thing you
picked, so the lists and the settings are never on the same side.

1. Open **Logic**, the last mode tab.
2. On the left, pick what the rules are on: **The whole scene**, **Every** one of a Library object
   placed in the scene, or a **Model**. Rules on a Library object run on each copy, and "This thing"
   means that copy.
3. Press **Add a behaviour**. It starts with a **When play starts** box. Double-click a behaviour
   (or press F2) to rename it.
4. Add boxes where you work: right-click empty canvas and pick **Add a box here...**, or press
   **Space** (the search opens at the mouse, or in the middle of the canvas when the mouse is
   elsewhere), and type to search. Let go of a link over empty canvas and the
   search shows only boxes that can take it, and links the one you pick. Drag a field from the
   **Logic list** onto the canvas for Get or Set. The **Boxes** tab on the left lists every box
   too. Click a box to put it on the canvas, then drag from a pin to a pin to link
   them. Thick white pins are **What happens next**: link a box's **Then** to the next box's
   **Go**. The other pins carry values, coloured and named by their C# type (`int`, `float`,
   `bool`...). Type in **Search boxes** to find a box by its name, its C# words (`+=`, `%`,
   `int.Parse`), its note or its group; every word you type must match, as in the Library.
   Groups with a match open and the rest hide; empty the search (or press Esc) and the groups
   are folded as you left them.
5. Click a box to change it in the Inspector: what it names, its type where it has one, and
   the values of pins with nothing linked to them. What a box names is picked from a list of
   what exists (see [Picked from a list](#picked-from-a-list)), so a typo can't quietly break it.
   The Inspector shows one thing at a time under a header that names it: the picked box, or what
   you picked in the Logic list, or the behaviour when nothing is picked. **Lock** keeps it on one
   box while you click others. Typed names change on Enter or clicking away; Esc puts the old
   name back.
6. Press **Play** (F5) to try the rules. Stop puts everything back.

**Tidy up**, in the strip above the canvas (also **Edit > Tidy up boxes**), puts the open
behaviour's boxes in neat columns flowing left to right from the When boxes, using the same
`tf_graph::auto_arrange` as Materials. When play starts keeps its place, and you can undo it.
**Show whole graph** (F) fits every box into view.

**Things to fix**, in the strip under the canvas, lists boxes that point at nothing (no screen,
button or object picked, or one that's gone) and what C# would refuse: a link C# can't make by itself
(with the Convert box to add), a local variable used outside its block, a variable nothing
declares, changing a constant, maths on a type that has none. It also lists boxes with no name
and boxes that nothing starts, each with **Show me**.

## Ready-made rules

Under Add a behaviour, **Ready-made rules** lists whole behaviours by what they do in the game
(`logic_ui/ready.rs`, `READY`). It is open while the picked thing has no behaviours. Each one adds
real, linked boxes, named for the rule, with nothing in Things to fix:

- On a thing: Collect when touched (the coin's rules from Coin hunt), Spin around, Bob up and down.
- On the whole scene: Count the score, Count the score and win at 5, Countdown clock.

What a rule needs comes with it, as one undo step (`add_ready_rules`): Collect when touched adds Count
the score to the scene when no scene rules keep a Score, ticks Trigger zone and adds the Pickup sound
as Coin.wav when there is none. A rule that shows You win or Time's up adds that Message screen
when it is missing.

Methods, Enums, Structs, Controls and Layers sit in a folded group, "For coders", which opens by
itself once one of them is used (or the layers are changed).

## Picked from a list

Every box that names something picks it from a list in the Inspector, never from a typed
name:

| The box names | The list holds | Something new |
|---|---|---|
| A screen (Show screen, Hide screen) | The screens from Menus and HUD | Make it in Menus and HUD |
| A button (When a button is pressed) | Every button on every screen, with its screen | Add it in Menus and HUD |
| An object (Every copy of, Find by name) | The Library objects placed in the scene, and models | Find by name: **Another name...** for one thing, like Coin 12 |
| A variable (Variable, Set variable, Change variable...) | These rules' fields and local variables, then the values your screens show or set (like the HUD's Health) and UiScale | **New variable...** adds a field; picking a screen's value adds it as a public field too |
| A message | Every message a box or a button sends or hears | **New message...** |
| A timer | Every timer these rules start or hear | **New timer...** |
| A key, axis, input button, phone button or force mode | The names Unity and your Controls know | Add a control under Controls |

A name typed after **New ...** is kept when you press Enter or **Use**, so the box and the
fields don't change while a name is half typed. Picking on one box changes that box only, also on
a copy of another box. Renaming a variable for every box that uses it is done under **Fields**.
Local variable boxes and Text with values still take typed words (Text with values has **Put
in**, which adds a variable's `{name}`).

Screens, buttons and objects are linked, not named: a box keeps the thing's fixed key
(`LogicNode::link`: `screen:3`, `button:12`, `builtin:coin`, `model:2`) and its name follows the
thing, so renaming the screen, button or object never breaks the box. Screens have fixed ids
for this (`tf_ui::Screen::id`), and a button's Show screen and Hide screen actions follow them
the same way (`UiDoc::follow_screen_ids`). The names are worked out from the links every frame
(`EditorApp::follow_links`, `tf_logic::links`), on the scene and on what History last recorded,
so following a rename is never an undo step of its own and Undo takes a rename back from the
boxes too. Play mode, Show as C# and the exports still read the name, which is always the
thing's name now. A box whose thing was deleted keeps the name and shows in **Things to fix**
("there is no screen called ..."), and links again if a thing with that name comes back.

Projects from 0.9.0 and before have names only: on opening, each screen gets an id, and each box and
button action links to the screen, button or object with its name (case and spaces at the ends
don't matter, as in Play mode), taking its spelling. A name that nothing has stays as it was and
shows in Things to fix.

## The boxes

| Group | Boxes |
|---|---|
| When | When play starts, Every step, Every frame (`Update`), After every step (`LateUpdate`), When a key is pressed, When a key is let go, When something enters, When something leaves, When something touches this, When something stops touching this, When a timer ends, When a message arrives, When a button is pressed, When this is made (`Awake`), When shown (`OnEnable`), When hidden (`OnDisable`), When destroyed (`OnDestroy`) |
| Do | Move, Set position, Push, Set game speed (`Time.timeScale =`), Start repeating timer (`InvokeRepeating`), Stop timer (`CancelInvoke`), Turn these rules on or off (`enabled =`), Show text, Send message, Show screen, Hide screen, Start timer, Stop play, Destroy (`Destroy`), Hide and Show (`SetActive`), Play a sound (`PlaySound`), Write to the log (`Debug.Log`) |
| Decide and wait | If (a No that goes straight to another If is `else if`), Repeat (with its counter `i`), While, For each (with its `Item`), Break, Continue, Wait, Wait until (`WaitUntil`), Stop waiting chains (`StopAllCoroutines`) |
| Variables | Variable, Set variable, Change variable (`+=`), Take from variable (`-=`), Count up (`++`), Count down (`--`), Local variable, Field of (`thing.Get<Enemy>().health`), Set field of |
| Values | int, float, double, bool, string, char, Position, X, Y and Z of, Vector2, x and y of, Color, r, g, b and a of, This thing, The player, Nobody (`null`), Position of, Distance, Is the player, Random number, Seconds played, Game speed (`Time.timeScale`), These rules are on (`enabled`) |
| Things and turning | Set rotation, Turn (`transform.Rotate`), Look at, Set size, Rotation of, Forward, right and up of, Size of, Name of, Every copy of (`FindAll`), Find by name (`Find`), Rotation from angles (`Rotation.Euler`), Angles of (`.EulerAngles`), Turn a position (`rotation * position`), Combine rotations (`a * b`), Rotation facing (`Rotation.LookRotation`), Make a copy (`Instantiate`), Attach to (`SetParent`), Let go (`SetParent(null)`), Parent of (`transform.parent`) |
| Math | Add, Take away, Times, Divide, Remainder (`%`), Negative, Scale a position, Length of (`.Length`, `.magnitude`), Direction of (`.Normalized`, `.normalized`), Dot, Cross, Clamp length (`Vector2.ClampMagnitude`) |
| Mathf | Abs, Min, Max, Clamp, Round, Floor, Ceil, Round to int, Floor to int, Square root, Power, Sin, Cos, Lerp, Move towards, PI, Atan2, Move towards angle, Rad2Deg |
| Compare and logic | Is the same as (`==`), Is not the same as (`!=`), Is more than, Is less than, Is at least (`>=`), Is at most (`<=`), Not, And, Or, Pick one (`?:`) |
| Text | Join text, Text with values (`$"..."`), Length of text, Upper case, Lower case, Text contains, Replace in text, Part of text (`Substring`) |
| Lists | New list, Add to list, Insert into list, Remove from list, Remove at, Clear list, Count of list, List contains, Number of item (`IndexOf`), Get item (`[i]`), Set item (`[i] =`), Sort list, Reverse list |
| Arrays | New array (`new int[n]`), Length of array |
| Convert | Round down to int (`(int)`), To float, To double, To text (`ToString()`), Read an int from text (`int.Parse`), Read a float from text (`float.Parse`) |
| The player | Walk the player (`Player.Move`), Is on the ground (`isGrounded`), Jump speed, Facing of the player and Set facing (`Player.facing`), Play animation (`Animator.CrossFade`), Set animation speed (`Animator.speed`), Playing animation, Stride of |
| Phones | When a phone joins, leaves, is swung, is shaken, throws; When a phone button is pressed or let go; Buzz phone, Recentre phone; Phone tilt, twist, turn, pointer, swing speed, stick, button held; Is a phone joined, Phones joined. Phones join through Drop Motion: docs/MOTION.md |

Every box's hover note, in the list and on the canvas, says what it does, where to use it, and
its C# line. A group's hover note says how many boxes it holds. The list, with pins, is
`crates/tf_logic/src/vocab.rs`; where to use each box is `vocab/uses.rs`. When and Do start
open; the rest start folded.

- **Every step, Every frame and After every step** (picture:
  docs/design/unity-csharp/app-every-frame.png). Every step runs 60 times a second on every
  computer, as Unity's `FixedUpdate`: things that move, bump or count belong there. **Every
  frame** runs once each time the screen is drawn, as `Update`, so more often on a fast computer;
  its Seconds is that frame's time (`Time.deltaTime`). Use it for what only has to look smooth,
  like a camera easing after the player. **After every step** runs at the end of each step, after
  every other chain of that step, as `LateUpdate`, for following something that just moved.
  Every frame starts with the first step; a key goes down for one frame only, as `GetKeyDown`.
- **A thing's life** (picture: docs/design/unity-csharp/app-life.png). **When this is made**
  (`Awake`) runs when a thing comes into the game, at the start of play or as a copy, before any
  When play starts. **When shown**, **When hidden** and **When destroyed** (`OnEnable`,
  `OnDisable`, `OnDestroy`) run at the next step after Show, Hide or Destroy, even though a
  hidden or destroyed thing's other rules wait; a destroyed thing's fields last until that chain
  has run, and a Wait in it ends it. **Turn these rules on or off** (`enabled`) stops these
  rules starting chains (waiting chains carry on); **These rules are on** reads it. **Wait until**
  (`WaitUntil`) checks its Is it so once a step and goes on when it is true. **Stop waiting
  chains** (`StopAllCoroutines`) ends these rules' chains that are waiting. **Start repeating
  timer** (`InvokeRepeating`) ends after First seconds and then every Every seconds, until
  **Stop timer** (`CancelInvoke`); When a timer ends hears each one.
- **Set game speed** (`Time.timeScale`) slows the game (0.3 for slow motion) or stops it (0 for a
  pause menu). At 0, steps, timers and Wait stop, but Every frame, keys and screen buttons still
  work, so a Resume button or Escape read in Every frame can set it back to 1. The editor's speed
  buttons show the same speed.
- **When something enters / leaves** work on things set to **Trigger zone** in their Physics
  settings. **When something touches this** works on solid things, and fires when the player walks
  into the thing or steps onto it, as Unity's `OnCollisionEnter`. Besides Other it gives
  **Point** (where they touched), **Normal** (the surface's direction there, pointing away from
  Other toward this thing, so up when this lands on the ground) and **Speed** (how fast they came
  together, metres a second: a crash that only breaks above 5). **When something stops touching
  this** (`OnCollisionExit`) fires when that thing moves away again (picture:
  docs/design/unity-csharp/app-touches.png).
- **Move** and **Set position** work on any thing; set it to **Moved by logic** for smooth bumps.
  **Push** works on things set to **Pushed by physics**.
- **Wait** waits, then carries on; other chains keep running meanwhile.
- **Send message** reaches every behaviour on the next step.
- **When a button is pressed** starts when the player presses the button with that name on a
  screen from Menus and HUD; **Show screen** and **Hide screen** show and hide screens by name.
  A screen's fill-ins, bars and sliders read and set variables by name. See docs/GAME-UI.md.
- **Destroy** takes a thing out of the game for good, like Unity's `Destroy(gameObject)`: it
  isn't drawn, bumps nothing, sets off no zone, its rules stop, and play frees its physics body
  and what its rules kept. The chain that destroys its own thing still runs to its end that step,
  as in Unity. Stop brings everything back, because play never changes the scene.
- **Hide** and **Show** are Unity's `SetActive(false)` and `SetActive(true)`: a hidden thing
  isn't drawn, bumps nothing and sets off no zone, and its own rules (timers too) wait until
  Show puts it back where it was. An empty Thing on all three is the thing the rules are on;
  the player can't be destroyed or hidden.
- **Play a sound** plays one of the scene's sounds once, from where its thing is (everywhere,
  for the whole scene's rules). Pick the sound in the box's settings: a Library sound picked
  there is copied into the scene, so the scene file and a built game have it, and it follows
  its thing as it moves. C#: `PlaySound("Coin")`.
- The **Sound** group is Unity's AudioSource (picture: docs/design/unity-csharp/app-sound.png):
  **Play sound on loop** (`PlaySoundLooping("Engine")`) plays a sound over and over, from its
  thing and following it, or everywhere on the whole scene's rules, for music. **Stop sound**
  stops it (with no sound picked, every sound from that thing), **Set sound volume** (0 to 1)
  and **Set sound pitch** (1 as recorded, 2 an octave up and twice as fast, up to 3) change it
  while it plays, and **Is sound playing** is true while it does, as the speakers tell it, so it
  can lag a frame. Stop play and Load scene fade the rules' sounds out.
- The **Animation clips** group is Unity's Animator on a layer above the walking, for the
  character you play as in Third-person (picture: docs/design/unity-csharp/app-animation.png):
  **Play clip** (`PlayClip("Wave")`) plays one of its own clips from the start over its walking,
  **Fade into clip** blends into it over some seconds (`Animator.CrossFade`), **Stop clip** blends
  back to the walking, **Set clip speed** plays the clip faster or slower, and **Is clip playing**
  is true while a clip plays. A clip that doesn't loop goes back to the walking at its end, and
  **When a clip ends** (`WhenClipEnds(string clip)`) starts its chain then, for one clip or, with
  none picked, any. The walking itself (Idle, Walk, Run, Jump, Fall) is The player group's Play
  animation and Set animation speed. Pick clips from the
  character's own, made in Characters and Rigging. Only the character animates so far: models
  and Library objects have no clips.
- The **Effects** group is Unity's ParticleSystem (picture: docs/design/unity-csharp/app-effects.png):
  **Play effect** (`PlayEffect("Sparks", thing, offset)`) plays the scene's effect, made in
  Effects mode, at a thing (an empty Thing is the rules' own; link The player for the player),
  moved by Offset and following it as it moves. A repeating effect plays until **Stop effects**
  (`StopEffects(thing)`), which lets the particles already out fade. Effects are drawn over the
  view, so for now a hill or a wall doesn't hide them.
- The **Colours and light** group changes how things look while playing (picture:
  docs/design/unity-csharp/app-colours.png): **Set colour** (`SetColor(thing, color)`, Unity's
  `renderer.material.color`) multiplies a thing's own colours by a colour, so white shows it as
  made, on Library objects, Model-mode models and their copies. **Set sun colour**
  (`SetSunColor(color)`) and **Set sun brightness** (`SetSunBrightness(1f)`) change the sunlight;
  the sky keeps its own colours. Stop puts everything back. There are no lamps yet, only the sun.
- See **Types and variables** below for fields, local variables and constants.

## The player's own code

How the player walks, jumps, turns and picks its animations is game rules like any other, so it
can be read and changed. **The player** in the Logic list (under The whole scene) holds two
behaviours, made by `tf_logic::player_code`:

- **Player movement**: Every step calls Accelerate (the keys, turned the way the camera looks,
  times `walkSpeed`, and `runTimes` with Shift; speeding up by `acceleration` a second, less in
  the air by `airControl`), CountJumpPress and CountTimeOffGround (a jump pressed just before
  landing, or just after walking off a ledge, still counts: `jumpBufferSeconds`,
  `coyoteSeconds`), TryToJump (letting go of Space while rising halves the up speed), then **Walk
  the player**, SlowAtWalls and FaceWhereItWalks (`turnDegrees` a second, Mathf.MoveTowardsAngle).
  Show as C# reads like a Unity character controller.
- **Player animation**: Every step picks Idle, Walk, Run, Jump or Fall (PickAnimation) and plays
  it with **Play animation**, as fast as the feet move (AnimationSpeed: speed divided by **Stride
  of**, from half to twice normal).

A new scene (File > New scene, and the one Terra Forge opens with) starts with them. Scenes from
0.10.0 and before keep the built-in code until **Show as boxes** under The player adds the same
two behaviours; it is one step in History. While any rules have a Walk the player box, the
built-in walking is off (the camera still follows by itself); while any have a Play animation
box, the built-in choosing of clips is off. Delete the behaviours to go back to the built-in
code. Set velocity also works on the player now: across the ground and up.

The boxes do exactly what the built-in code does: `crates/tf_logic/tests/player_code.rs` walks
the same ten seconds of keys (walking, running, turning, tapped and held jumps, a wall) both ways
in first and third person and gets the same feet and speed on every step, and the same animation
and speed as `tf_anim::locomotion::Animator`. C# scripts can't walk or animate the player yet,
so **Turn into a C# script** leaves these behaviours as boxes; Show as C# still shows them. The
cameras, physics, menus and the pause box stay built in, as they are in Unity.

## Types and variables

Logic has C#'s types, shown by their C# names: `int` (whole numbers), `float` (numbers with a
point, Unity's usual number), `double`, `bool` (true or false), `string` (text), `char` (one
letter), and Terra Forge's `Position` and `Thing`. Hover a type for what it holds.

There are three kinds of variable, as in C# (picture: docs/design/logic-types/3-fields-and-locals.png):

- **Fields** belong to the behaviour, one set for each thing it runs on, and last while playing.
  They are listed under **Fields** in the Logic list and at the top of **Variables** in Add a box,
  with **Get** and **Set** buttons. Each has a name, a type, a starting value, **Public** (other
  rules and screens can read it; otherwise it is private, as C# advises), **Constant** (it
  never changes) and **Shared** (one value for every thing the rules are on, C#'s `static`). A
  Thing field starts as null; set it in When play starts.
- **Local variables** are made by a **Local variable** box in a chain. A chain is a C# method, so
  the variable exists from that box to the end of its block (the chain, an If's Yes or No, a
  Repeat's Each time) and is gone when the chain ends. Boxes after it can read and set it; using
  it anywhere else is a Thing to fix, as the C# compiler would refuse it. The Variables list
  shows the locals the picked box can use.
- **Parameters**: a When box's values, such as Every step's Seconds, and Repeat's `i`, which only
  exists inside Each time.

Naming a variable that doesn't exist on Variable, Set variable or Change variable adds a public
`float` field of that name, so a quick score works at once and C# still has its declaration.

Links follow C#'s conversions: an `int` goes into a `float` or `double` by itself, but a `float`
into an `int`, or a number into a `string`, needs a Convert box (Things to fix names it). Math
boxes work in the type of what is linked in, as C# does: `int` and `int` make `int`, `int` and
`float` make `float`, Add with a `string` joins text. **Works in** in the Inspector can fix the
type instead. Division is C#'s: two ints drop the fraction (7 / 2 is 3), a float divided by 0
is Infinity, and an int divided by 0 pauses play with the error C# gives. Floats compare
exactly. Show text writes a bool as True or False, as C# does.

Old scenes carry over: each variable name a behaviour's boxes used becomes a public `float`
field starting at 0, with a C# name made from it ("high score" becomes `highScore`), and a
Repeat's times become an `int`. Screens match names ignoring case, spaces and punctuation, so a
HUD showing "high score" still finds it. Scenes saved now need this version or later to open
their Logic.

## Things and turning

Unity's transform and Find, with Terra Forge's names (picture:
docs/design/unity-csharp/app-things-and-turning.png):

- **Rotation** is a type like the others, for fields, locals, lists and pins: which way something
  faces. It is Unity's `Quaternion` under Terra Forge's name, as `Position` is Unity's `Vector3`.
  You give it angles in degrees: **Rotation from angles** turns around Z, then X, then Y, as Unity's
  `Quaternion.Euler`, and **Angles of** gives them back from 0 to 360, as `eulerAngles`. The
  Inspector shows a rotation as its three angles. A Rotation starts as no turn at all
  (`Rotation.Identity`), and its text is Unity's: `(0.00000, 0.70711, 0.00000, 0.70711)`. Is the
  same as is Unity's `==`, very nearly the same numbers.
- A thing's front is its -Z side, the way the camera looks before it turns, and turning left
  around Y adds, as the camera's turn does. **Forward, right and up of** gives the three
  directions, each 1 metre long: Forward times a speed into Move walks a thing the way it faces.
- **Turn** turns a thing by angles around its own axes, from the way it faces now, as Unity's
  `transform.Rotate`. From Every step, multiply by Seconds for a steady spin. **Set rotation**
  faces it a set way, **Look at** turns its front towards a position, staying upright, and
  **Rotation facing** is the rotation that faces along a direction (`LookRotation`).
- Two Turns, two Moves, or a Move and a Turn in one chain all count, as in C#: a box that reads
  where a thing is or how it faces sees what the boxes before it did, even on a thing that physics
  carries.
- **Set size** makes a thing a number of times its model's size, the same in every direction, and
  its body in physics grows or shrinks with it, keeping its speed. Unity's `localScale` is a
  Vector3; Terra Forge things grow evenly. A size below 0 pauses play.
- **Every copy of** gives a `List<Thing>` of every copy of the Library object or model named in
  the box, in the order they were placed; **Find by name** gives the thing with that exact name
  (like Coin 12), or else the first copy of the object with that name, or `null`. Names ignore
  case. **Name of** gives a thing's name, or "the player".
- Game rules can't turn or resize the player yet; Rotation of the player is the way it looks.

### Copies and attaching

Unity's `Instantiate` and `SetParent` (picture:
docs/design/unity-csharp/app-copies-and-attaching.png):

- **Make a copy** copies a thing to a position and rotation and goes on along Then; its **Copy**
  pin is the new thing, and only exists after the box, in its block, as a C# local. Link Position
  of a spawn point, or of a gun, to make it there; a typed position is a spot in the world, as
  `Instantiate(bullet, Vector3.zero, Quaternion.identity)` is.
- A copy is everything the original is: its model or object, its size, its physics settings, and
  its rules. Its fields start as the original's are at that moment, as Unity copies a
  component's fields (lists and arrays are its own, not shared). Its **When play starts** runs at
  the start of the next step, as Unity's `Start` does, and then its other rules run as usual.
  Copying a copy works the same.
- Copies are named after what they copy: "Coin copy 1", "Coin copy 2". **Every copy of** and
  **Find by name** find them with the placed ones.
- Things attached to the thing are copied too, and attached to the copy in the same places, as
  Unity copies a GameObject's children.
- **Attach to** fixes a thing to a Parent where it is now: from then on it goes where the parent
  goes and turns as it turns, every step after physics moves the parent. Parent can be the
  player, to carry something. Physics doesn't push an attached thing; **Let go** (or Attach to
  nobody) gives it back to physics where it is, at rest. Moving or turning an attached thing moves
  where it sits on its parent, as setting a child's position does in Unity. **Parent of** gives
  what it is attached to, or nobody.
- Mistakes pause play: copying or attaching the player, attaching a thing to itself or to
  something attached to it, and more than 10,000 copies in play at once (make copies when
  something happens, like a key or a timer, rather than every step).
- Destroying a copy comes with the guides work's Destroy box.

## Other things' fields

Unity's `other.GetComponent<Enemy>().health`, with Terra Forge's `Get` (picture:
docs/design/unity-csharp/app-other-things-fields.png):

- **Field of** reads a public field of another behaviour on a thing, and **Set field of** sets
  it. Pick the **Behaviour** (by its C# class name, as `Get<Enemy>()`) and the **Field** in the
  Inspector; the box's value pin takes the field's type. The box reads as
  `Field of: Enemy.health`, and Show as C# writes `bullet.Get<Enemy>().health -= 10;` style lines.
- Only **Public** fields can be reached, as in C#; a private one, a missing behaviour or field,
  setting a constant, and a field of one of the behaviour's own enum or struct types are Things
  to fix. Two behaviours with the same class name must agree on the field, as C# needs each class
  to have its own name.
- A **Shared** field (C#'s `static`) has one value for every thing its rules are on: each thing
  sees a change at once, a copy shares it, and a shared list is the one list. Field of reads it
  without a Thing, as `Enemy.alive`. A constant is shared too, as C# makes every `const` static.
- While playing, a thing without that behaviour pauses play, naming the thing ("Rock has no Enemy
  rules"), and so does a null Thing, C#'s `NullReferenceException`.
- These boxes reach graph behaviours. A C# script reaches any behaviour with
  `thing.Get<Enemy>()`; a graph can't reach into a C# script yet.

## Calling other things

Unity's `other.GetComponent<Enemy>().TakeDamage(10)` and `other.SendMessage("Hit", 2.5f)`
(picture: docs/design/unity-csharp/app-calls-and-messages.png):

- **Call on** runs a public method of another behaviour on a thing. Pick the **Behaviour** and the
  **Method** in the Inspector; the box takes the method's parameters as inputs and gives back its
  **Result**, and reads as `Call on: Enemy.TakeDamage`. The method runs at once, on that thing's
  own fields, then the chain goes on along Then, as a C# call does. If the method waits, its
  Result is the type's default and the rest of it carries on later.
- Tick **Public** on a method under Methods to let other behaviours call it; Show as C# writes it
  `public int TakeDamage(int amount)`. A private method, a missing behaviour or method, and a
  method that takes or gives back one of its behaviour's own enum or struct types are Things to
  fix, as for fields.
- **Send message to** sends a message with a name and a number to one thing only. That thing's
  **When a message arrives** boxes with the same name start on the next step, with the number in
  their **Value** pin. **Send message** still sends to everything, with a Value of 0. C# writes
  `thing.SendMessage("Hit", 2.5f)` and `void WhenMessageArrives(string message, float value)`.
- While playing, a thing without that behaviour, a null Thing (`NullReferenceException`) and calls
  more than 200 deep (`StackOverflowException`) pause play, naming the problem.

## Keys and the mouse

Unity's `Input` class, in the Keys and mouse group (picture:
docs/design/unity-csharp/app-keys-and-mouse.png). These boxes give a value and are usually read
in **Every step**, as a Unity script reads `Input` in `Update`:

- **Is key held** (`Input.GetKey`), **Key went down** (`GetKeyDown`) and **Key came up**
  (`GetKeyUp`) take a key's name: a letter, a digit, Space, Enter, Up, Shift, Control, Alt, F1 and
  so on, picked from the list or typed. Unity's `KeyCode` names work too (Return, UpArrow,
  Alpha1), and Show as C# writes `KeyCode.Space`. Mouse0, Mouse1 and Mouse2 are the mouse buttons,
  as in Unity, so **When a key is pressed** works for them too. Left and right Shift are one key.
- **Is mouse button held** (`Input.GetMouseButton(0)`): 0 is left, 1 right, 2 the middle.
- **Mouse position** (`Input.mousePosition`) is in pixels from the bottom left of the game view.
  It stays where it was while the mouse looks around; Tab frees the mouse. **Mouse movement**
  (`Input.mousePositionDelta`) is this step's movement in pixels, up and right positive, and
  **Mouse wheel** (`Input.mouseScrollDelta.y`) the wheel's notches.
- **Axis** (`Input.GetAxis`) reads Unity's default axes: Horizontal (A and D, Left and Right) and
  Vertical (W and S, Up and Down) ease toward -1, 0 or 1 at 3 a second and jump to 0 when turned
  round, as Unity's Input Manager; Mouse X, Mouse Y and Mouse ScrollWheel are the mouse's
  movement and wheel times 0.1. **Axis (raw)** (`GetAxisRaw`) has no easing. **Move input** is
  Horizontal and Vertical as one Vector2, no longer than 1.
- **Is input button held**, **Input button went down** and **Input button came up**
  (`Input.GetButton("Jump")`) read Unity's default buttons: Jump (Space), Fire1 (left mouse or
  Control), Fire2 (right mouse or Alt), Fire3 (middle mouse or Shift), Submit (Enter or Space)
  and Cancel (Escape). Another axis or button name is a Thing to fix.
- In the editor, Escape stops play and Tab frees the mouse, so the game doesn't see them. The
  player still walks with WASD; your own controls read the same keys.
- **Controls** in the Logic list are the game's own named controls, shared by all its rules and
  saved with the scene, as entries in Unity's Input Manager (picture:
  docs/design/unity-csharp/app-your-own-controls.png). Each has a name and its keys, with commas
  between them ("F, Mouse0"). Is input button held and the rest read it by name, as
  `Input.GetButton("Shoot")`. Give it **Negative keys** and it is an axis too, from -1 to 1 and
  eased like Horizontal, for Axis (`Input.GetAxis("Throttle")`). A control named like one of
  Unity's buttons (Jump) takes that button's place. A control with no name or no keys, two with
  one name, and a box naming a control that isn't there are Things to fix. Changing the controls
  is one step in History.
- **Gamepads** (the first one plugged in, through the gilrs library) read as Unity's joystick
  (picture: docs/design/unity-csharp/app-gamepad.png).
  Its buttons are keys named Pad A, Pad B, Pad X, Pad Y, Pad LB, Pad RB, Pad Back, Pad Start, Pad
  Left Stick, Pad Right Stick, Pad LT, Pad RT and Pad Up, Down, Left and Right, in the key lists
  and in your own controls ("F, Pad X"). The first ten are Unity's `KeyCode.JoystickButton0` to
  `JoystickButton9`, in that order, and Show as C# writes them that way. Unity's default buttons
  take the pad as Unity does: Jump on Pad Y, Fire1 and Submit on Pad A, Fire2 and Cancel on Pad B,
  Fire3 on Pad X. The left stick moves Horizontal and Vertical too: whichever of keys and stick is
  pushed further wins, and the stick ignores the middle 0.19 as Unity's dead zone, with no easing.
  Axis also reads Pad Left X, Pad Left Y, Pad Right X and Pad Right Y (-1 to 1, up positive) and
  Pad Left Trigger and Pad Right Trigger (0 to 1). The player's own walk still uses WASD; read the
  stick in your rules to move with it.

## Physics

Unity's Rigidbody and Physics, in the Physics group (picture:
docs/design/unity-csharp/app-physics.png). Setting a velocity, a spin, a force or gravity works
on things whose **Moves** is **Pushed by physics**, as only a thing with a Rigidbody can be in
Unity; on anything else it pauses play and says so. Show as C# writes `thing.Rigidbody.…`:

- **Velocity of** and **Set velocity** (`linearVelocity`) in metres a second. Velocity of reads
  any thing (zero for one that stays still) and the walking player.
- **Add force** (`AddForce`) with a **Mode**, as Unity's `ForceMode`: Force and Acceleration act
  over one step, like an engine or wind, and Impulse and VelocityChange at once, like a hit or a
  jump pad. Force and Impulse move a heavier thing less. **Push** stays as it was.
- **Spin of** and **Set spin** (`angularVelocity`) in radians a second about X, Y and Z.
- **Use gravity** (`useGravity`) turns gravity on or off. **Mass of** (`mass`) is the weight in
  kg from the thing's Physics settings.
- **Ray** (`Physics.Raycast`) looks along a line from a point for up to Length metres and goes on
  along Then with what it found: **Hit** (false when nothing is there), the **Thing** (nobody
  for the ground, the player for the player), the **Point**, the surface's **Normal** and the
  **Distance**. As in Unity, trigger zones and things the line starts inside are passed through,
  so a ray from inside a thing finds what is beyond it. What it found only exists after the Ray
  box, in its block, as C#'s `out RaycastHit` does.
- **Things near** (`Physics.OverlapSphere`) lists every thing reaching into a ball around a
  point, nearest first: solid things, trigger zones and the player. The ground isn't a thing.
- Physics answers from the last step: a thing made or moved this step is seen by rays from the
  next one, as in Unity.
- **Layers**, as Unity's (picture: docs/design/unity-csharp/app-layers.png). Every thing is on
  one of 32 layers, picked in its Physics section; the player and the ground are on Default.
  **Layers** in the Logic list names them (Unity's Default, TransparentFX, Ignore Raycast, Water
  and UI are there already and keep their names) and, for each, which layers it **bumps into**:
  untick one and things on the two pass through each other, as Unity's layer collision matrix.
  **Layer of** (`thing.layer`), **Set layer**, **Layer** (`LayerMask.NameToLayer`, -1 for no such
  name), **Layer mask** (`LayerMask.GetMask("Ground", "Enemy")`, names with commas) and **Layers
  pass through** (`Physics.IgnoreLayerCollision`, while playing). Ray and Things near take a
  Layers mask: Ray starts at -5, Unity's `DefaultRaycastLayers` (everything but Ignore Raycast),
  and Things near at -1, every layer. Changing the layers is one step in History.

## Levels

**Load scene** (`SceneManager.LoadScene("Level2")`), in the Scenes and saving group, goes to
another level: when the step ends, the scene file of that name in the same folder as this one
plays in its place, from its start (picture: docs/design/unity-csharp/app-levels.png). Pick the
scene in the Inspector from the scene files beside this one; save this scene first so they can be
found. Saved values stay, as in Unity; everything else (things, fields, shared fields) starts as
that scene has it. **Scene name** (`SceneManager.GetActiveScene().name`) is the name of the scene
playing.

In the editor, your scene is kept aside, with its History and any unsaved changes (which also go
to the autosave), while other levels play, and **Stop** puts it back as it was. Saving, opening or
starting a scene waits until play stops. **Build game** puts every scene Load scene can reach,
from this one and from each other, inside the game file. A level with C# scripts can play in the
editor but can't go into a built game yet: only the first scene's scripts are built into it.

## Saved values

Unity's PlayerPrefs, in the Scenes and saving group (picture: docs/design/unity-csharp/app-saving.png): values
that stay when play stops and when the game closes, like a high score or the last level reached.
Each is kept under a key you name, as an `int`, a `float` or a `string`:

- **Save int**, **Save float** and **Save string** (`PlayerPrefs.SetInt`, `SetFloat`,
  `SetString`). Saving under a key again replaces what was there, whatever its type.
- **Load int**, **Load float** and **Load string** (`GetInt`, `GetFloat`, `GetString`) give what
  is saved under Key, or **Default** when nothing is, or it was saved as another type.
- **Has saved value** (`HasKey`), **Delete saved value** (`DeleteKey`) and **Delete all saved
  values** (`DeleteAll`).
- **To JSON** and **From JSON** (`JsonUtility.ToJson`, `JsonUtility.FromJson<Slot>`) turn one of
  your structs into JSON text and back, each field by its name (`{"level":3,"at":{"X":1,"Y":2,"Z":3}}`),
  so **Save string** can keep a whole save slot. Pick the struct From JSON makes in the
  Inspector (picture: docs/design/unity-csharp/app-json.png). Fields the text leaves out keep
  their default, and text that isn't JSON pauses play.
  A thing in a struct is written as `null`, as ids only last while playing.
- Each game keeps its own saved values, by its name (the one in the Build tab, or the scene's), in
  a file in your user data folder (`saved/<game name>.json`, beside TerraForge's settings), as
  Unity keeps PlayerPrefs for each product. The file is written a moment after a value changes and
  when play stops, so playing in the editor and the built game share them on the same computer.

## Lists and arrays

A variable's type can be one value, a `List` or an array, picked beside its type in the
Inspector: `List<int> scores` or `int[] scores`, of any C# type. A **List** grows and shrinks
while playing (Add, Insert, Remove, Clear); an **array** has a fixed number of slots, set when it
is made. A List field starts empty and an array field starts with three slots; both can be given
starting items in the Inspector. Get item and Set item count from 0 and work on both.

They behave as C#'s do:

- Lists and arrays are reference types: setting a variable to another variable's list makes both
  name the same list, so adding through one shows in the other. Each thing a behaviour is on gets
  its own list, as each C# object gets its own `new List<int>()`.
- A number past the end stops play with the error C# gives (`ArgumentOutOfRangeException` for a
  list, `IndexOutOfRangeException` for an array).
- **For each** runs Each item once for every item, in order, with the item in its `Item` pin,
  which only exists inside Each item. Adding to or taking from a list while For each goes through
  it stops play (`InvalidOperationException`), as in C#; setting an array's slots doesn't.
- **While** checks its bool before each turn. A While that goes round more than 10,000 times in
  one step pauses play, so one that never stops can't freeze the editor.
- **Break** leaves the loop it is in and goes on along the loop's Then. **Continue** skips the rest
  of this turn. Either one outside a Repeat, While or For each is a Thing to fix, as C# refuses it.
- Screens show numbers and bools, so list fields aren't offered to them.

## Unity's library

The boxes a Unity script reaches for most, with Unity's names and Unity's answers
(picture: docs/design/logic-types/app-mathf.png):

- **Mathf**: Abs, Min, Max and Clamp work on `int` and `float`, as Mathf's do (a `double` is a
  Thing to fix). Round and Round to int take a half to the even number, as Unity does: 2.5 gives
  2, 3.5 gives 4. Sin and Cos take radians. Lerp keeps T between 0 and 1 and works on `float`,
  `Position`, `Vector2` and `Color`; Move towards never goes past its target and works on
  `float`, `Position` and `Vector2`.
- **Vector2** and **Color** are types like the others, for fields, locals, lists and pins. Add
  and Take away work on both, and Is the same as is Unity's near match (closer than about
  0.00001). Their text is Unity's: `(3.00, 4.00)` and `RGBA(1.000, 0.000, 0.000, 1.000)`.
  A Color starts as clear (0, 0, 0, 0) as C#'s `default` does; the Color box starts red.
- **Vectors**: Length of, Direction of and Dot work on `Position` and `Vector2`. Show as C#
  writes them `.Length` and `.Normalized` for a Position (Terra Forge's own type, with capitals)
  and `.magnitude` and `.normalized` for a Vector2 (Unity's).
- **Text**: Text with values fills in variables by name, `Score: {score}`, as C#'s `$"..."`
  does; a name that isn't a field or a local in scope is a Thing to fix. `{{` writes a brace.
  Part of text past the end stops play with `ArgumentOutOfRangeException`.
- **Sort list** puts numbers, text, chars and bools in order; sorting positions or things is a
  Thing to fix, as C# can't compare them. **Reverse list** turns a list back to front.
- **Write to the log** shows its newest line in the strip above the view while playing, like
  Unity's Console, for any type.

## Your own methods, enums and structs

Each behaviour can have its own methods and types, listed under **Methods**, **Enums** and
**Structs** in the Logic list like Fields (pictures: docs/design/logic-types/app-methods.png and
app-enums-structs.png). They are its C# class's own methods and nested types.

- **Methods.** Add a method under Methods: a name, parameters with their types, and, ticked under
  Gives back, the type it gives back (otherwise it is `void`). Its **Method** box starts its chain,
  the way a When box does, and its title is the method's C# line, `int Bonus(int score, float
  times)`. The parameters come out of the Method box as pins that only exist in its chain. A
  **Return** box ends the chain with the value (`return x;`); a method that gives something back
  must reach a Return on every path, or it is a Thing to fix, as C# refuses it. A **Call** box runs
  a method: one input for each parameter, and a Result pin the boxes after it can use (C# writes
  `int bonusResult = Bonus(10, 1.5f);`). A method can call itself; more than 200 calls inside one
  another stops play with C#'s `StackOverflowException`. Wait can't be used inside a method.
  Renaming a method renames its boxes.
- **Enums.** An enum is a type with a set of named values, like `Weapon` with Sword, Bow and Wand.
  It can be the type of a field, a local variable, a list or a parameter. An **Enum value** box
  gives one value (`Weapon.Bow`), and its text is the value's name, as C#'s is.
- **Switch** has one Then for each case and a default. On an enum it has a case for each value;
  on an `int`, `string` or `char` the cases are typed in its settings. Each case ends with
  `break;` in C#, so a **Break** inside a Switch is a Thing to fix (C# would leave only the
  Switch, not the loop around it).
- **Structs.** A struct is a type made of fields, like an `Enemy` with a `name` and `health`. A
  **new** box makes one from its fields, a **Fields of** box reads them, and **Set field** changes
  one on a variable (`boss.health = 40;`). A struct is copied when it is set, as in C#: setting a
  copy's field leaves the original as it was. A struct that holds itself is a Thing to fix (C#'s
  CS0523).
- An enum or struct can be deleted only when nothing uses it, so no field is left without a type.

## While playing

- Rules run sixty times a second, before physics, in a fixed order, so the same input gives the
  same game.
- **Show text** shows its text in the strip above the view for 4 seconds.
- A mistake (moving nobody, pushing something physics doesn't move, a value used outside its
  chain) pauses play and says which box. **Show me** stops play and opens the rules at the box;
  **Go on** carries on.
- More than 10,000 boxes or repeat turns in one chain in one step pauses play too, so a Repeat
  that is far too big can't freeze the editor. Each chain counts its own, so 300 things each
  running their own rules every step play on: only a loop that never stops reaches it.
- Rules run inside Terra Forge's engine, with no .NET. When play starts, each graph is worked out
  once: each box gets a number, and its links, pin types and variable go in tables, so running
  never searches the graph. Maths on `int`, `float`, `double` and `bool` (typed values, variables,
  Repeat's `i`, Add to Remainder, Negative, comparing, Not, And, Or and the number Convert boxes)
  is worked out on plain numbers instead of values. The answers, errors and box counts are the
  same either way; it is about six times faster than in 0.9.0, and a test fails if it slows
  down again.

## Show as C#

Open **Show as C#** in the Inspector. Each event becomes a method with the box's C# name
(`WhenPlayStarts`, `EveryStep`, `WhenSomethingEnters(Thing other)`), named events become `if`
checks on the name, If becomes `if`, Repeat becomes `for`, Wait becomes `await Wait(...)` in an
`async` method, While becomes `while`, For each becomes `foreach (int item in scores)`, lists use
`using System.Collections.Generic;` and `.Add`, `.Count` and `[i]`, fields are written at the top of the class (`public float score = 0f;`), a Local
variable box is a declaration in its method (`float distance = ...;`), and Change variable is
`+=`. Your own enums and structs are written inside the class (`public enum Weapon { Sword, Bow
}`, `public struct Enemy { ... }`), and your methods after the events (`int Bonus(int score)`),
with Call as `Bonus(10)` and Switch as `switch`. Lines from the picked box are bold. **Copy the
C#** puts it on the clipboard, and **Turn into a C# script** replaces the boxes with the same
rules in C# (docs/CSHARP.md); Ctrl+Z turns it back.

## Saving

Behaviours save in the scene file's `logic` section as `behaviours.json`. Old scene files open
with no behaviours. Every change is one step in History.

## Checked so far

Things and turning: `crates/tf_logic/tests/things.rs` (Turn from Every step spins a quarter turn
a second, two Turns in one chain both count, Look at points the front at the target, Set size
grows a thing that physics pushes, Every copy of and Find by name, Rotation fields and maths
against Unity's numbers, and turning nobody, turning the player and a size below 0 pausing play),
`crates/tf_logic/tests/others.rs` (Field of and Set field of change one enemy's health and
leave the others', a shared field counts three enemies and a copy, a constant reads through the
class, and each mistake before and during play), a graph reaching another behaviour giving the
same text as its C# (`crates/tf_csharp/tests/run.rs`), `crates/tf_logic/tests/copies.rs` (a copy is placed, named, found, starts its own rules with the
fields the original had; Attach to carries a crate on a turning cart and Let go drops it where it
was; copying a horse copies its rider onto it; copying the player, a ring and 10,000 copies pause
play; Copy outside its block is a Thing to fix), a graph copying, attaching and reading where the
copy went giving the same text in C# (`crates/tf_csharp/tests/run.rs`),
`crates/tf_logic/src/rotation.rs` (Quaternion.Euler's order against a value from Unity, the
angles back, and LookRotation), `crates/tf_physics/tests/world.rs` (a body grows with Set size
and keeps falling), and a graph using them giving the same text in C# in
`crates/tf_csharp/tests/run.rs`.

Speed: `crates/tf_logic/tests/speed.rs` (300 things each running about 100 boxes a step play
without pausing, and a Repeat turn of `sum += i * 2` stays under 250 nanoseconds in an optimised
build; the Checks workflow runs it that way), and `crates/tf_logic/tests/fast.rs` (600 made-up
graphs of number and bool maths, with ints divided by 0 among them, give the same fields and the
same mistakes with the plain-number maths on and off).

Tests: Hello when play starts; a door that opens when the player walks into its zone; Wait
carries on after the right number of steps; Repeat and Change variable; a Repeat over the limit
pauses play and names the box; timers, keys and Seconds played; an event's value used outside its
chain; every box has a title, C# name and help; the same rules give the same game; Show as C# for
a door and for values, ifs and repeats; adding rules is one undoable step; rules run in Play and
leave the scene as it was; and behaviours come back from a saved scene. Not checked: the canvas
on screen. Types and variables: `crates/tf_logic/tests/types.rs` (a local in its chain, a local
used after its block, Repeat's `i`, C# division, a link that needs a cast, joining and
converting text, a constant, an old scene carrying over, a note and C# line for every box), the
search tests in `src/search.rs`, and a graph and its Show as C# giving the same answers in
`crates/tf_csharp/tests/run.rs` (runs where .NET 10 is installed). Lists and arrays:
`crates/tf_logic/tests/lists.rs` (Add, Count and Get item, For each over an array, While with
Break, a While that never stops, Continue, an item past the end, changing a list inside its For
each, two variables sharing one list, Break outside a loop, `else if`, each thing's own list), and
a list and For each giving the same answer in C# in `crates/tf_csharp/tests/run.rs`. Unity's
library: `crates/tf_logic/tests/library.rs` (rounding a half, Clamp on ints, Mathf on a double,
Lerp on a Position and a Color, Vector2 adding and its length, Direction of, string methods,
Part of text past the end, Text with values and a name that doesn't exist, Sort and Reverse,
sorting positions, Write to the log, and the C# line of new boxes), and one graph using them giving
the same text in C# in `crates/tf_csharp/tests/run.rs`.
