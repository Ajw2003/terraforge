# C# scripts

A behaviour can be a C# script instead of a Logic graph. Scripts use the same words as the
graph's boxes (docs/LOGIC.md), so a graph shown as C# runs as it is, and **Turn into a C# script**
carries on a graph in code. Scripts run in Play mode beside the graphs and can send each other
the same messages.

Source of truth: `scripting/TerraForge.Scripting/` (what a script can use, and the program that
runs scripts), `crates/tf_csharp` (finding .NET, building and running) and
`apps/terraforge/src/csharp_ui.rs` (Logic mode and Play). Change this note with them.

## What you need

The free **.NET 10 SDK** from Microsoft: https://dotnet.microsoft.com/download/dotnet/10.0. You
install it yourself; TerraForge doesn't ship any of .NET. TerraForge finds it on the PATH, in
`DOTNET_ROOT`, in `~/.dotnet` and in the usual install folders, and says what to get when it
isn't there or is an older version. People who only use Logic graphs never need it.

## Writing a script

1. In **Logic** mode, pick what the script is on (the scene, a Library object or a model) and press
   **Add a C# script**. It starts with a short example.
2. Write in the middle. The line numbers on the left turn orange where there is a mistake.
3. **Check the script** in the Inspector builds it without playing and lists any mistakes, with a
   plainer word for the commonest ones (a missing `;`, a misspelt name, a `1.5` that needs `1.5f`).
4. Press **Play**. The first time, getting the scripts ready takes a few seconds; after that the
   same scripts start at once.

```csharp
using TerraForge;

public class Door : Behaviour
{
    [Tweak] public float openHeight = 3f;
    bool open;

    void WhenMessageArrives(string message, float value)
    {
        if (message == "Open") open = true;
    }

    void EveryStep(float seconds)
    {
        if (open && Position.Y < openHeight)
            MoveBy(Me, new Position(0, 2f * seconds, 0));
    }
}
```

The class must say `: Behaviour`. Each script is one class; two scripts can't use the same class
name. The methods are plain methods, written without `override`, and any you don't need are left
out:

| Method | When it runs |
|---|---|
| `WhenPlayStarts()` | once, on the first step |
| `EveryStep(float seconds)` | every fixed step, 60 a second (Unity's `FixedUpdate`) |
| `EveryFrame(float seconds)` | once a frame, after the frame's steps (Unity's `Update`); at `Time.timeScale` 0 keys and screen buttons still arrive |
| `AfterEveryStep(float seconds)` | at the end of each step, after every `EveryStep` (Unity's `LateUpdate`) |
| `WhenClipEnds(string clip)` | a clip the character played with `PlayClip` reached its end |
| `WhenMade()` | when the thing comes into the game, before `WhenPlayStarts` (Unity's `Awake`) |
| `WhenShown()`, `WhenHidden()`, `WhenDestroyed()` | the step after the thing is shown, hidden or destroyed (Unity's `OnEnable`, `OnDisable`, `OnDestroy`); they run though the thing is away |
| `WhenSomethingEnters(Thing other)`, `WhenSomethingLeaves(Thing other)` | a thing goes in or out of this trigger zone |
| `WhenSomethingTouches(Thing other, Touch touch)` | something touches this thing: `touch.point`, `touch.normal` and `touch.speed`, as Unity's `Collision` (the one-parameter form still works) |
| `WhenSomethingStopsTouching(Thing other)` | something stops touching this thing, as `OnCollisionExit` |
| `WhenKeyPressed(string key)`, `WhenKeyReleased(string key)` | a key, such as `E` or `Space` |
| `WhenMessageArrives(string message, float value)` | a message sent by a script or a graph, one step later, with its number (the one-parameter form still works) |
| `WhenTimerEnds(string timer)` | a timer started with `StartTimer` |
| `WhenButtonPressed(string button)` | the player pressed a button on a screen from Menus and HUD, one step later |

A behaviour can use `Me`, `Player`, `Position`, `PositionOf(thing)`, `Distance(a, b)`,
`IsPlayer(thing)`, `MoveBy`, `SetPosition`, `Push`, `ShowText`, `SendMessage`, `ShowScreen`,
`HideScreen`, `StartTimer`, `StopPlay`, `Random(from, to)`, `SecondsPlayed`, `Vars["name"]` and `await Wait(seconds)` in an
`async void` method. `Position` has `X`, `Y` and `Z` in metres, `Length`, `Normalized`, and
`Position.Dot`, `Position.Cross`, `Position.Lerp` and `Position.MoveTowards`. Unity's `Mathf`,
`Vector2` (with `x`, `y`, `magnitude` and `normalized`), `Color` (with `r`, `g`, `b`, `a` and
`Color.red` and friends) and `Debug.Log` are there with Unity's names and answers: `Mathf.Round`
takes a half to the even number, and `==` on a `Vector2` or a `Color` is Unity's near match.
Things turn and grow as the Things and turning boxes say: `Rotation` (Unity's `Quaternion`, with
`Rotation.Euler`, `Rotation.LookRotation`, `Rotation.Identity`, `.EulerAngles`, `*` to combine or
turn a `Position`, and Unity's `==`), `RotationOf(thing)`, `SetRotation`, `Turn(thing, x, y, z)`,
`LookAt(thing, position)`, `SetSize`, `SizeOf`, `ForwardOf`, `RightOf`, `UpOf`, `NameOf`,
`FindAll("Coin")` (a `List<Thing>`) and `Find("Coin 12")`. `Instantiate(thing, position, rotation)`
(or `Instantiate(thing)` where it is) makes a copy and gives it back: the copy's behaviours start
with their fields as the original's are now (lists and arrays copied, not shared), and its
`WhenPlayStarts` runs at the start of the next step. `AttachTo(thing, parent)` (Unity's
`SetParent`), `Detach(thing)` and `ParentOf(thing)` attach things to each other or to the player.
`thing.Get<Enemy>()` gives the thing's `Enemy` behaviour, or null, as Unity's `GetComponent`: read
and set its public fields and call its public methods. A `static` field is shared by every thing
its class is on, as in Unity. `thing.SendMessage("Hit", 2.5f)` sends a message to that one thing's
behaviours; `SendMessage("Hit")` still sends to everything.
`enabled = false` stops a behaviour's event methods (not its waiting ones), `await WaitUntil(() => doorOpen)` waits a
step at a time, `StopAllCoroutines()` ends its waiting methods, and `StartRepeatingTimer("spawn", 1f, 3f)` and
`StopTimer("spawn")` are Unity's `InvokeRepeating` and `CancelInvoke` for `WhenTimerEnds`.
`PlaySoundLooping("Engine")`, `StopSound("Engine")`, `SetSoundVolume("Engine", 0.5f)`, `SetSoundPitch("Engine", 1.5f)` and
`IsSoundPlaying("Engine")` work on sounds from the behaviour's thing, as Unity's AudioSource on it would.
`PlayClip("Wave")`, `CrossFadeClip("Wave", 0.25f)`, `StopClip()`, `SetClipSpeed(2f)`,
`IsClipPlaying("Wave")` and the event `WhenClipEnds(string clip)` play the Third-person character's own clips over its walking.
`PlayEffect("Sparks", Me, new Position(0f, 1f, 0f))` and `StopEffects(Me)` play and stop the scene's effect on a thing.
`SetColor(Me, new Color(1f, 0.2f, 0.2f))` tints a thing, as `renderer.material.color`, and `SetSunColor(color)` and
`SetSunBrightness(0.5f)` change the sunlight, as `RenderSettings.sun`.
`SceneManager.LoadScene("Level2")` plays another scene when the step ends, and `SceneManager.GetActiveScene().name`
says which is playing.
`PlayerPrefs` keeps ints, floats and strings between plays (`SetInt`, `GetInt("best", 0)`, `HasKey`, `DeleteKey`,
`DeleteAll`), shared with the graphs' Saving boxes. `JsonUtility.ToJson(slot)` and `JsonUtility.FromJson<Slot>(text)` write
and read a struct's public fields as JSON, the same text as the To JSON and From JSON boxes.
`Time.time`, `Time.deltaTime` (a frame's seconds in `EveryFrame`, a step's elsewhere), `Time.fixedDeltaTime`
and `Time.timeScale` (set it to 0 to pause) are Unity's `Time`.
Unity's `Input` reads keys, the mouse, axes and buttons as the step saw them: `Input.GetKey(KeyCode.Space)`,
`GetKeyDown`, `GetKeyUp`, `GetMouseButton(0)`, `mousePosition`, `mousePositionDelta`, `mouseScrollDelta`,
`GetAxis("Horizontal")`, `GetAxisRaw` and `GetButton("Jump")`, with the same keys, axes and buttons as the
Keys and mouse boxes (docs/LOGIC.md), and the game's own Controls from the Inspector by name.
A gamepad reads as Unity's joystick: `KeyCode.JoystickButton0` (A) to `JoystickButton9`, the pad keys by
name (`Input.GetKey("Pad RT")`), the left stick in Horizontal and Vertical, and the axes `Pad Left X` to
`Pad Right Trigger`. The host sends them in each step's line as `"pad"`: left stick x and y, right
stick x and y, left and right trigger.
`mousePosition` is a `Vector2` here, where Unity's is a `Vector3`.
`thing.Rigidbody` is Unity's Rigidbody: `linearVelocity`, `angularVelocity`, `mass`, `useGravity` and
`AddForce(force, ForceMode.Impulse)`, with the same rules as the Physics boxes. `Physics.Raycast(origin,
direction, out RaycastHit hit, maxDistance)` gives `hit.thing`, `hit.point`, `hit.normal` and `hit.distance`, and
`Physics.OverlapSphere(position, radius)` gives a `List<Thing>` (Unity gives colliders). Both take Unity's
`layerMask` last (`Physics.DefaultRaycastLayers` and `Physics.AllLayers` when left out). `thing.layer` reads
and sets a thing's layer, `LayerMask.NameToLayer`, `LayerToName` and `GetMask` use the names under Layers in
the Logic list, and `Physics.IgnoreLayerCollision(a, b)` makes two layers pass through each other while playing.
`Console.WriteLine` and `Debug.Log` show their last line in the strip above the view while playing. A behaviour's public `int`, `float`, `double`
and `bool` fields show in screens' fill-ins and bars by name (case, spaces and punctuation
ignored), and a screen's slider or toggle sets the public fields of that name. `Vars["name"]`
still works the same way for older scripts; a field is the C# way.

## Phones

Phones joined through Drop Motion are read with `Phone(1)` (numbers 1 to 8): `LeftRight`,
`AwayToward`, `Twist`, `Turn`, `TurnDegrees`, `PointerX`, `PointerY`, `SwingSpeed`, `Swinging`,
`StickX`, `StickY`, `Joined`, `Held("A")`, `TiltMove(speed)` and `StickMove(speed)`. `BuzzPhone`,
`RecentrePhone` and `PhonesJoined` work as the boxes do, and these methods run when phones act:
`WhenPhoneJoins(int phone)`, `WhenPhoneLeaves(int phone)`, `WhenPhoneSwung(int phone, float strength)`,
`WhenPhoneShaken(int phone)`, `WhenPhoneThrows(int phone, float power, float angle, float aim)`,
`WhenPhoneButtonPressed(int phone, string button)` and `WhenPhoneButtonReleased(int phone, string button)`.
They are in `Phones.cs`; docs/MOTION.md says what each does.

## Tweaks

A field marked `[Tweak]` (a `float`, `int` or `bool`) shows in the Inspector once the script has
been checked or played. Changing it there changes it for that behaviour only; **Reset** goes back
to the value in the script. Tweaks save with the scene and are undoable.

## Mistakes while playing

A mistake in a script (an exception) pauses play, and the strip names the file and line. **Show
me** stops playing and opens the script with the line marked. A step that runs for more than two
seconds, such as a loop that never ends, stops the scripts and says so.

## Safety

A script is a program: it runs with the same access you have. Scripts you write or change in
TerraForge run straight away. Scripts that came with a scene file wait: the first Play asks
**Run the scripts**, **Play without them** (the graphs still run) or **Cancel**, and asks again
each time such a scene is opened.

## How it runs

TerraForge writes the scene's scripts into a small project with `TerraForge.cs` and `Host.cs`
(in a `terraforge-csharp` folder in the computer's temporary folder, one folder per set of
scripts, the newest six kept) and builds it with `dotnet build`. The built program runs on its own,
and TerraForge sends it one line of JSON each fixed step and reads back one line of what the
scripts did:

- `{"start": {"player": id, "things": [[id, x, y, z, qx, qy, qz, qw, size, name, kind]], "behaviours": [{"class", "me", "tweaks"}]}}`,
  answered with `{"ok": true}` or an error.
- `{"step": {"n", "first", "player": [x, y, z], "yaw", "moved": [[id, x, y, z, qx, qy, qz, qw, size]], "events": [{"kind":
  "enters" | "leaves" | "touches", "me", "other"}], "keys": [["down" | "up", key]], "messages",
  "made": [[id, original, x, y, z, qx, qy, qz, qw, size, name, kind]], "attached": [[child, parent]],
  "mouse": [x, y, moved x, moved y, wheel], "controls": [[name, [keys], [negative keys]]]}}` (controls
  only when they changed),
  answered with `{"commands": [{"set": [id, x, y, z]}, {"turn": [id, qx, qy, qz, qw]}, {"size": [id, s]}, {"push": [id, x, y, z]}, {"text": "..."},
  {"copy": [id, original, x, y, z, qx, qy, qz, qw]}, {"attach": [child, parent]}, {"attach": [child]},
  {"message": "..."}, {"message_to": [id, "...", value]}, {"stop": true}]}`. `messages` is a list of
  `[name, to, value]`, where `to` is null for a message to everything.
- `made` lists copies made since the last step: by the graphs (the scripts copy the original's
  behaviours onto them) and by the scripts themselves (they learn the name TerraForge gave). A
  script's copy has an id it picks, with bits 60 and 61 set, so it is the same id on both sides;
  the graphs' copies have bit 61 only.
- Commands also take `{"velocity": [id, x, y, z]}`, `{"spin": [id, x, y, z]}`, `{"force": [id, x, y,
  z, mode]}` and `{"gravity": [id, on]}`.
- Before it answers a step, the program can ask physics questions, one line each, and wait for
  `{"answer": ...}`: `{"ask": {"ray": [x, y, z, dx, dy, dz, max or null]}}` (answered with
  `[thing or null, px, py, pz, nx, ny, nz, distance]` or null), `{"ask": {"near": [x, y, z, r]}}`
  (the things' ids) and `{"ask": {"body": id}}` (`[vx, vy, vz, sx, sy, sz, mass, pushed, gravity]`
  or null).
- The first step, and any step after the graphs change a saved value, carries `"saved": {key: {"int": 3}}`
  (or `{"float": 0.5}`, `{"string": "..."}`); `PlayerPrefs` answers with `{"save": [key, {"int": 3}]}`,
  `{"delete_saved": key}` and `{"delete_all_saved": true}` commands.
- An error is `{"error": {"class", "message", "file", "line"}}`; `{"quit": true}` ends it.
- `--describe` prints each class's tweaks and `[Action]` methods.

Within a step the graphs run first, then the scripts: waiting methods that are ready, then
`WhenPlayStarts`, zone and touch events, keys, timers, messages, and `EveryStep`. Things are passed
by id, never by pointer. The program is stopped when play stops.

## Not built yet

Open in VS Code with full suggestions, `[Action]` methods as graph boxes, graph variables shared
with `Vars`, changing a script while playing, and the lessons.

## Checked so far

Tests: a graph shown as C# moves a door and shows text exactly as the graph does, step for step;
tweaks are listed and set; a build mistake names the file and line; a thrown exception pauses play
at its line; a loop that never ends is stopped; printing doesn't break the step lines; scripts
from a scene file ask before they run; a build mistake opens the script; a graph turns into C#
and back with undo; Play builds and runs a script; compiler output and SDK lists are read
(Windows paths too); and two scripts with one class name are named. The tests that build C# skip
on a computer without the .NET 10 SDK; the Checks workflow installs it. Not checked: the editor
on screen, and Mac and Windows.
