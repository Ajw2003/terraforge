# Plan: everything Unity's C# gives a game, in Terra Forge's Logic
Date: 2026-12-20. Status: approved by the owner on 2026-12-20 with all four picks (Rotation, Every frame and After every step, inheritance and interfaces as boxes, speed first). Slice 1 built; section 8 says how it came out.

Builds on: `2026-12-20-logic-types-design.md` (C# types, scope, lists, Unity's library, methods,
enums and structs, all in v0.9.0) and `2026-12-19-logic-graph-design.md` (Logic, Show as C#,
C# scripts). Works beside the guides task, which is adding **Destroy**, **Hide** and **Show**
(`SetActive`) and **Play a sound** for the Coin hunt guide.

Pictures: `docs/design/unity-csharp/1-coverage-map.png`, `2-slices.png`, `3-faster-runner.png` (the plan; section 8 has how slice 1 came out).

## 1 What the owner asked
"I want to be able to have all the functionality of unity c# here so I can build a game properly
and have it run more efficiently being with the engine wrote in rust."

With the rules set earlier for Logic: C# names and C# meaning, scope as taught, lists and arrays,
every C# and Unity building block as a box with a name that makes sense here, and every group
foldable, searchable and explained on hover.

Success: any small-to-medium Unity game (a platformer, a shooter, a collect-a-thon with menus,
saves and several levels) can be built in Logic boxes alone, runs inside the Rust engine with no
.NET, and Show as C# still writes C# that a Unity programmer reads as normal Unity code.

## 2 Unity's scripting, against Terra Forge today (v0.9.0)

Have = works now. Partial = some of it. Missing = not there. Elsewhere = another task is building it.

| Unity | Terra Forge today | Status |
|---|---|---|
| **The C# language** | | |
| int, float, double, bool, string, char, const | All, with C# names | Have |
| Fields, public/private, locals with block scope, parameters | All | Have |
| if/else if, for, while, foreach, break, continue, switch | All | Have |
| Your own methods, return values, recursion | Method, Return, Call | Have |
| enum, struct | Enums and Structs | Have |
| `List<T>`, arrays | Lists and Arrays groups | Have |
| `Dictionary<K,V>`, `Queue`, `Stack`, `HashSet` | None | Missing |
| class with inheritance, `virtual`/`override`, interfaces | One behaviour is one class; no "builds on" | Missing |
| Properties (`get`/`set`), `static` fields and methods | None | Missing |
| Events and delegates (`event Action`, `UnityEvent`) | Send message (a string to everyone, next step) | Partial |
| try/catch/throw | Errors pause play | Missing |
| **The life of a script (MonoBehaviour)** | | |
| `Start` | When play starts | Have |
| `FixedUpdate` | Every step (60 a second, `seconds` = `Time.fixedDeltaTime`) | Have |
| `Update`, `LateUpdate` | None (only the fixed step) | Missing |
| `Awake`, `OnEnable`, `OnDisable`, `OnDestroy` | None | Missing |
| Turning a script on and off (`enabled`) | None | Missing |
| **Things in the world (GameObject and Transform)** | | |
| `transform.position`, move by | Position of, Set position, Move | Have |
| `transform.rotation`, `Rotate`, `LookAt`, `forward` | None: Logic can't turn anything | Missing |
| `localScale` | None | Missing |
| Parent and child (`SetParent`, `transform.parent`) | Scene groups in the editor only | Missing |
| `Instantiate` (prefabs) | Library objects are prefabs, but Logic can't make a copy | Missing |
| `Destroy`, `SetActive` | Being added for the guides | Elsewhere |
| `Find`, `FindObjectsOfType`, tags | This thing, The player, Is the player | Partial |
| `GetComponent<T>()`, another thing's fields and methods | None: a behaviour can't read another thing's fields | Missing |
| **Time** | | |
| `Time.deltaTime`, `Time.time` | Every step's seconds, Seconds played | Have |
| Coroutines, `WaitForSeconds` | Wait | Have |
| `WaitUntil`, `StopCoroutine` | None | Missing |
| `Invoke`, `InvokeRepeating` | Start timer, When a timer ends | Partial |
| `Time.timeScale` (slow motion, pause) | Pause and speed are editor buttons only | Missing |
| **Input** | | |
| Key went down / up | When a key is pressed / let go | Have |
| `Input.GetKey` (is it held now) | None | Missing |
| Mouse buttons, mouse position, mouse movement | None (the mouse looks around in play) | Missing |
| Gamepad buttons and sticks | None | Missing |
| Named actions and axes (`Horizontal`, "Jump") | None | Missing |
| Phones | Phones group (Drop Motion) | Have |
| **Physics** | | |
| Collisions and triggers (`OnTriggerEnter/Exit`, `OnCollisionEnter`) | When something enters, leaves, touches | Have |
| `OnCollisionExit`, contact point, normal, impact speed | None | Missing |
| `Rigidbody.AddForce` | Push (an impulse) | Partial |
| `velocity`, `angularVelocity`, gravity, kinematic | None in Logic (the engine has velocity) | Missing |
| `Physics.Raycast`, `OverlapSphere` | None in Logic (the engine has a ray) | Missing |
| Layers (what hits what) | None | Missing |
| **Sound, looks, animation** | | |
| `AudioSource.Play` | Being added for the guides | Elsewhere |
| Stop, volume, pitch, music that loops | Sound group: Play sound on loop, Stop sound, Set sound volume, Set sound pitch, Is sound playing | Have |
| `Animator`: play a clip, crossfade, speed, clip ended | Animation clips group and The player's Play animation, on the Third-person character | Partial |
| Play a Timeline (`PlayableDirector`) | None | Missing |
| Particle effects (`ParticleSystem.Play`) | Play effect, Stop effects (the scene's effect, on a thing) | Have |
| Change a colour or material (`renderer.material.color`) | Set colour tints a Library object, a model or a copy | Partial (colour only, not the material) |
| Lights on and off, colour, brightness | Set sun colour, Set sun brightness (the sun only: there are no lamps yet) | Partial |
| **Camera and UI** | | |
| Camera follow, look, field of view, shake, switch camera | Player camera only, set by the play mode | Missing |
| UI: show a screen, buttons, text and bars from fields | Show screen, Hide screen, When a button is pressed, fill-ins and bars read fields | Have |
| Set an element's text, colour or picture by name | None | Missing |
| **Scenes and saving** | | |
| `SceneManager.LoadScene` (levels), `DontDestroyOnLoad` | Load scene, Scene name; nothing is kept between scenes but saved values | Partial |
| `PlayerPrefs` (save and load between launches) | Saving group: Save, Load and Delete for int, float and string | Have |
| `JsonUtility` (save a struct) | To JSON, From JSON | Have |
| **AI and the rest** | | |
| `NavMeshAgent` (walk to a point around walls) | None | Missing |
| `Random.Range` for ints, `Random.insideUnitSphere` | Random number (a float) | Partial |
| More Mathf (Atan2, Tan, SmoothDamp, PingPong, Sign, InverseLerp) | Abs to Move towards, PI | Partial |
| `Quaternion` | None (see Rotation, slice 2) | Missing |
| `Debug.Log` | Write to the log | Have |
| `Debug.DrawLine`, Gizmos while playing | None | Missing |

Counted: 16 have, 6 partial, 36 missing, 2 being built elsewhere (picture 1).

## 3 Why speed comes first: what the runner does today

Logic runs inside the Rust engine already, so it doesn't pay for .NET at all. C# scripts are
different: they run as a separate .NET program that trades one line of JSON with the engine
every step, which is the slow road. This plan grows Logic so a whole game never needs that road.

I timed the runner as it is (a test on this cloud computer, release build): **about 140
nanoseconds a box**. That is fine for one door. Two things stop a full game:

1. **One limit for the whole game.** More than 10,000 box runs in one step pauses play, and that
   count is shared by every behaviour on every thing. 100 enemies each running 100 boxes a step
   is already 10,000, so the game pauses as if it were stuck.
2. **Every box looks itself up again every time.** Each pin read finds the box in the graph,
   works out its type, copies its settings and copies the value. Fields are found by position,
   but locals and loop counters are found in sorted maps. None of this changes while playing.

The fix (slice 1, picture 3) is what game engines do with scripts: turn each graph into a flat
list of steps once, when Play starts. Each box gets a number, each field, local and counter gets
a numbered slot, and running is going down the list. The 10,000 limit becomes a limit for each
chain, as a stuck loop is about one chain, so a big game never trips it and a stuck loop still
does. Aim: 10 times faster (about 15 nanoseconds a box), measured by a test that fails if it
gets slower. Show as C#, saving and every box stay the same; the graph you see doesn't change.

Doing this first means every later slice is built once, on the new runner, not built on the old
one and then moved.

## 4 The slices, most game-critical first

Each slice is one PR with tests, a check in the running app with screenshots, a hover note and
"where to use it" for every new box, the matching C# in Show as C# and in `TerraForge.cs` (so a
graph and its C# give the same answers in the parity test), and docs/LOGIC.md and the Glossary
updated. New groups start folded and are found by the box search, as now.

| # | Slice | New boxes (C# name) | What it lets you make |
|---|---|---|---|
| 1 | **Faster runner** | none | Games with hundreds of things running rules |
| 2 | **Things at play time** | Make a copy (`Instantiate`), Turn (`Rotate`), Set rotation, Rotation of, Look at (`LookAt`), Forward, Right, Up of, Set size (`localScale`), Attach to (`SetParent`), Every copy of (`FindObjectsOfType`), Find by name (`Find`), the `Rotation` type | Shooting bullets, spawning enemies and coins, turning doors, things that face the player |
| 3 | **Talking to other things** | Field of (`other.GetComponent<Enemy>().health`), Set field of, Call on (`other.GetComponent<Enemy>().TakeDamage(10)`), Send message to (one thing, with a value), Shared fields (`static`) | Damage, pickups that change the player's score, a game manager every rule can read |
| 4 | **Input** | Is key held (`Input.GetKey`), mouse buttons, Mouse position, Mouse movement, gamepad buttons and sticks, named actions with keys and pad buttons ("Jump", "Move"), the Vector2 `Move` axis | Your own controls, aiming with the mouse, playing with a gamepad |
| 5 | **Physics** | Velocity of, Set velocity, Add force (Force, Impulse, Acceleration, as `ForceMode`), Gravity on/off, Ray (`Physics.Raycast` with what it hit, where, its normal), Things near (`OverlapSphere`), When something stops touching (`OnCollisionExit`), the hit's point and speed, layers | Guns that hit what they point at, ground checks, explosions, jump pads |
| 6 | **The life of a script and time** | Every frame (`Update`), After every step (`LateUpdate`), When this is made (`Awake`), When shown, When hidden (`OnEnable`, `OnDisable`), When destroyed (`OnDestroy`), Turn this behaviour on/off (`enabled`), Wait until (`WaitUntil`), Stop waiting chains (`StopAllCoroutines`), Game speed (`Time.timeScale`), Repeat timer (`InvokeRepeating`) | Pause menus, slow motion, smooth cameras, clean-up when an enemy dies |
| 7 | **Levels and saving** | Load scene (`SceneManager.LoadScene`), Keep between scenes (`DontDestroyOnLoad`), Save a value, Load a value, Has saved value, Delete saved value (`PlayerPrefs`), Save a struct / Load a struct (`JsonUtility`) | Several levels, a high score that stays, save slots |
| 8 | **Sound, animation and effects** | Stop sound, Volume, Pitch, Music, Play a clip (`Animator.Play`), Crossfade, Animation speed, When a clip ends, Play a Timeline, Start / stop an effect (`ParticleSystem`), Set colour (`material.color`), Light on/off, brightness, colour | Footsteps, hit flashes, cutscenes, explosions, a torch that flickers |
| 9 | **Camera and screens** | Camera follow, Camera look at, Field of view, Shake, Use camera, Set text, Set bar, Set picture, Set colour of an element, Screen point to world (`ScreenToWorldPoint`) | Your own camera, health bars over enemies, dialogue boxes |
| 10 | **The rest of C#** | `Dictionary<K,V>`, `Queue<T>`, `Stack<T>`, `HashSet<T>`, Try / Catch / Throw, properties (`get`/`set`), events (`event Action`) other behaviours listen to, `Random.Range` for ints, the rest of Mathf | Inventories, turn queues, safe loading, cleaner bigger games |
| 11 | **Builds on and Can do** (inheritance and interfaces) | A behaviour that builds on another (`class Boss : Enemy`), Replace a method (`override`), Can do lists (`interface IDamageable`), Is a (`is`, `as`) | One Enemy behaviour that every enemy kind builds on |
| 12 | **Walking around walls** | Walk to (`NavMeshAgent.SetDestination`), Path to, Stop walking, Has arrived, the walkable map from the terrain and solid things | Enemies that chase you around rocks and through doors |
| 13 | **Seeing it run** | Draw line, Draw sphere while playing (`Debug.DrawLine`, Gizmos), values on links, stop points on a box | Finding out why a rule doesn't do what you meant |

Slices 2 to 5 are the core of nearly every game, so a playable shooter or platformer needs
slices 1 to 5 (picture 2). Slices 6 to 9 make it a finished game. Slices 10 to 13 make bigger
games easier to build and fix.

## 5 Choices for the owner

1. **The rotation type's name.** You kept `Position` and `Thing` instead of Unity's `Vector3` and
   `GameObject`.
   - a) `Rotation`, with its hover note saying Unity calls it `Quaternion`. Picked, because it
     matches the names you chose and says what it holds.
   - b) `Quaternion`, Unity's own name, which is harder to guess from the word.
2. **Every frame as well as every step.** Unity has `Update` (once a frame, as fast as the screen)
   and `FixedUpdate` (a fixed 60 a second). Terra Forge only has the fixed step, so a game plays
   the same on every computer.
   - a) Add **Every frame** and **After every step** (`Update`, `LateUpdate`), with a hover note
     that rules which move things belong in Every step. Picked, because a smooth camera and
     visual effects need the screen's rate, and it is what Unity teaches.
   - b) Keep only the fixed step.
3. **Inheritance and interfaces** (slice 11).
   - a) Boxes for them, as planned: a behaviour can build on another and list what it Can do.
     Picked, because they are part of C# as taught and big games lean on them.
   - b) Leave them to C# scripts, and build slices 12 and 13 sooner.
4. **The order.**
   - a) Speed first, then 2 to 13 as listed. Picked, for the reason in section 3.
   - b) Things at play time first, speed after. You see new boxes a slice sooner, but every box in
     slice 2 is then built twice.

## 6 What stays the same
- Old scenes open and play as before; no box changes its meaning.
- Every box keeps a C# line, a hover note and "where to use it", and every group stays foldable
  and searchable.
- Logic runs in the engine with no .NET; C# scripts still work beside it and get the same new
  words, so Turn into a C# script keeps working.
- Nothing is merged without your okay; each slice is its own PR.

## 7 Tests each slice adds
- The new boxes do what Unity does, in `crates/tf_logic/tests/` (one file each slice).
- A graph using them gives the same answers as its Show as C# in `crates/tf_csharp/tests/run.rs`
  (runs in CI, where .NET is installed).
- Every box has a title, C# line, hover note and "where to use it" (the existing check).
- The app is run, the new boxes used on a small scene, and screenshots added to the PR.
- Slice 1 adds a speed test: a fixed graph must stay under a time per box, and 300 things running
  100 boxes each must play without pausing.

## 8 How slice 1 came out
Measured on this cloud computer in an optimised build, one Repeat turn of `sum += i * 2` (two
boxes):

| Runner | Time a turn | Against 0.9.0 |
|---|---|---|
| 0.9.0 | 417 ns | 1x |
| With the tables worked out at Play | 153 ns | 2.7x |
| And number and bool maths on plain numbers | 67 ns | 6.2x |

- The aim was 10 times. Number and bool maths got 6 times; every other box (positions, text,
  lists, things) gets the tables, which made the same chain 2.7 times faster on their own. The
  rest of the time now goes on the chain's stack and on `Value`s for the boxes the plain-number
  maths doesn't cover. Positions, `Vector2` and Mathf can join the plain-number maths when later
  slices touch them.
- What was built is the "worked out once" idea in section 3, as tables rather than one flat list
  of steps: each box has a number, and its links, pin types and variable are read from tables by
  that number. The chain's stack still runs the boxes, so Wait, Break, Continue, Return and Call
  behave exactly as before.
- The 10,000 limit is for each chain in one step. 300 things each running about 100 boxes a step
  pause play in 0.9.0 and play on now.
- A speed test fails if the turn above takes more than 250 ns (Checks runs it in an optimised
  build), and 600 made-up graphs of number and bool maths, some dividing ints by 0, end with the
  same fields and the same mistakes with the plain-number maths on and off.

## 9 How slice 2 is split
Slice 2 comes as two PRs, so each is small enough to check properly.

- **2a, turning, size and finding (this PR):** the `Rotation` type, Set rotation, Turn, Look at,
  Set size, Rotation of, Forward, right and up of, Size of, Name of, Every copy of, Find by name,
  Rotation from angles, Angles of, Turn a position, Combine rotations and Rotation facing, in the
  folded "Things and turning" group, with the same C# in Show as C# and `TerraForge.cs`.
- **2b, making and attaching:** Make a copy (`Instantiate`) and Attach to (`SetParent`), with Let
  go and Parent of. They change which things exist and how they move together, so physics,
  drawing in Play and the C# host all need more work than 2a's boxes.
- Destroy, Hide, Show and Play a sound are being added by the guides work, so they are not in
  either part.

## 10 How slice 3 is split
- **3a, other things' fields:** Field of and Set field of (`thing.Get<Enemy>().health`), and
  Shared fields (`static`). Reaching another behaviour's field means a box has to know about the
  whole scene, not only its own graph, so this part builds that (`link_scene`, `scene_issues`).
- **3b, calling and messages:** Call on (`thing.Get<Enemy>().TakeDamage(10)`), with Public
  methods, and Send message to one thing with a value. Calling into another thing's rules runs
  its method on its own fields, which needs the runner to switch whose fields a chain uses. Built:
  Call on runs the target's Method box as a chain of its own, at once, on the target's fields;
  a method that waits keeps running in the target's own time. Send message to carries a number,
  which When a message arrives gives out as Value, in graphs and in C# alike.

## 11 How slice 4 is split
- **4a, keys and mouse:** Is key held, Key went down and Key came up (`Input.GetKey`), the mouse
  buttons as Mouse0 to Mouse2, Mouse position, Mouse movement, Mouse wheel, Unity's default axes
  (Horizontal and Vertical with Unity's easing, Mouse X, Mouse Y, Mouse ScrollWheel) and buttons
  (Jump, Fire1 to Fire3, Submit, Cancel), and Move input. The same `Input` class in C#.
- **4b, gamepads and your own controls:** gamepad buttons and sticks need a new library to read
  them, and named controls of your own ("Shoot" on a key and a pad button) need a place to set them
  up. Both are more than 4a's boxes, so they come as their own part.
  Built first: your own controls (Controls in the Inspector, saved in the logic section as
  controls.json and undone with the rules). Then gamepads, once the library (gilrs) got its yes:
  pad buttons as keys and Unity's JoystickButton0 to 9, the left stick in Horizontal and
  Vertical, and stick and trigger axes.

## 12 How slice 5 is split
- **5a, moving with physics and asking it:** Velocity of, Set velocity, Add force (Unity's four
  ForceModes), Spin of, Set spin, Use gravity, Mass of, Ray (`Physics.Raycast`, with what it hit)
  and Things near (`Physics.OverlapSphere`). C# scripts reach them through `thing.Rigidbody` and
  `Physics`; a script's ray is answered in the middle of its step, so the script host's protocol
  gains questions (`ask` and `answer`).
- **5b, touching:** When something stops touching (`OnCollisionExit`), and where and how hard a
  touch was (Point, Normal, Speed; C#'s `Touch`).
- **5c, layers:** layers for what hits what and what a ray sees, split from 5b because they add a
  setting to every thing and a matrix to the project. Built: a Layer in every thing's Physics
  section, Layers in the Logic list (names and what each bumps into, saved as the logic
  section's layers.json), five boxes, and Layers masks on Ray and Things near. The player stays
  on Default, and exports don't carry layers yet.

## 13 How slice 6 is split
- **6a, frames and speed:** Every frame (`Update`), After every step (`LateUpdate`), Game speed
  and Set game speed (`Time.timeScale`), and C#'s `Time`. Every frame needs the script host to
  hear about frames, not only steps, so it gets a `frame` line. At speed 0 the frame takes the
  keys and screen buttons, so pause menus work.
- **6b, a thing's life:** When this is made (`Awake`), When shown and When hidden (`OnEnable`,
  `OnDisable`), When destroyed (`OnDestroy`), turning a behaviour on and off (`enabled`), Wait
  until (`WaitUntil`), Stop waiting chains (`StopAllCoroutines`) and Repeat timer
  (`InvokeRepeating`). Built: When shown, hidden and destroyed run at the step after the change,
  as collision events do, so graphs and C# hear them alike; Stop timer (`CancelInvoke`) came with
  the repeating timer.
- **7a, saved values:** the Saving group, Unity's `PlayerPrefs` (Save int, float and string, Load
  int, float and string with a default, Has saved value, Delete saved value, Delete all saved
  values), kept for each game's name in the user data folder, and To JSON and From JSON
  (`JsonUtility`) for save slots of your structs. 7b brings Load scene and Keep between scenes.
- **7b, levels:** Load scene (`SceneManager.LoadScene`) and Scene name
  (`GetActiveScene().name`). In the editor the open scene is kept aside, with its history, and
  Stop puts it back; Build game carries every reachable level inside the game file. Keep between
  scenes (`DontDestroyOnLoad`) is left for later: a kept thing would need its model, physics and
  rules carried into another scene's world, and saved values already carry a score or a level
  reached from one scene to the next. Levels with C# scripts can't go into a built game yet.
- **8a, sound:** the Sound group, Unity's AudioSource: Play sound on loop, Stop sound, Set sound
  volume, Set sound pitch and Is sound playing, from the rules' thing and following it, with
  pitch in the mixer. 8b brings animation clips, 8c effects, colours and lights.
- **8b, animation:** the Animation clips group, Unity's Animator on a layer above the walking:
  Play clip, Fade into clip, Stop clip, Set clip speed, Is clip playing and When a clip ends,
  playing the Third-person character's own clips over its walking. 0.11.0's Play animation and
  Set animation speed (The player group) pick and pace the walking itself. Models and Library objects have no
  clips yet, so only the character animates.
- **8c, effects:** the Effects group, Unity's ParticleSystem: Play effect and Stop effects run
  the scene's effect on a thing while playing, drawn over the view. Colours and lights (8d)
  need the renderer to tint solid things and to have lights of its own, so they come next.
- **8d, colours and light:** the Colours and light group: Set colour (`renderer.material.color`)
  tints a Library object, a Model-mode model or a copy of either while playing, and Set sun
  colour and Set sun brightness change the sunlight. The renderer now multiplies a solid
  object's colours by its instance tint when the tint's alpha is above 0. Lamps (point and
  spot lights) need lights in the renderer, so they wait for a slice of their own.
