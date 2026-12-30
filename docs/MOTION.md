# Phones: motion control through Drop Motion

Phones become motion controllers with no app to install: players lean, twist, turn, point, swing,
shake and throw, and the Logic graph's **Phones** boxes (or C#) decide what that does. Up to 8
phones play at once.

![How a phone's movement reaches a Logic graph box](design/2026-12-19-drop-motion-logic.svg)

This is the first part of the motion and multiplayer design
(docs/design/2026-12-19-motion-and-multiplayer-design.md), built as
docs/design/2026-12-19-drop-motion-logic-design.md describes.

Source of truth: `crates/tf_motion` (the phones), `crates/tf_logic/src/run/phones.rs` (the boxes),
`scripting/TerraForge.Scripting/Phones.cs` (C#) and `apps/terraforge/src/phones_ui.rs` (the Phones
section). Change this note with them.

## What you need

- **Windows**, with **Drop Motion** installed. Drop Motion's runtime makes the computer's Wi-Fi
  hotspot, serves the page the phones open, and hands their movement to Terra Forge. Terra Forge's
  own version of that part comes later, for Mac and Linux too.
- **Pretend phones** work everywhere, with nothing installed: use them to make and check rules.

## Joining phones

1. Open **Window > Phones** (or press **Phones** beside Stop while playing): Phones opens as a tab beside the Inspector.
2. The first time, press **Drop Motion folder** and choose the folder Drop Motion is installed in.
3. Press **Start phones**. Terra Forge starts Drop Motion (or uses it if it is already running).
   The hotspot can take a minute.
4. Each player scans the two QR codes with their phone camera: **1. Join the Wi-Fi**, then
   **2. Open the controller**. Each phone gets a number and a colour, which its screen shows too.
5. Each phone shows in the list with its live values as bars, so you can see what it sends before
   you make a rule.

**Stop phones** lets the phones go and stops Drop Motion if Terra Forge started it. Phones stay
joined between plays.

## Straight ahead

The way a phone is held when it joins is straight ahead. **Recentre** (in the list, in the Recentre
phone box, or **Select** on the phone) makes the way it is held now straight ahead. Upright like a
TV remote and sideways like a game pad both work: leaning right is right either way.

## The boxes

Every box takes a **Phone** number, 1 to 8. Events give the number of the phone that did it, so one
rule can serve every phone.

| Kind | Box | What it gives |
|---|---|---|
| When | When a phone joins | Phone. Also on the first step for each phone already in |
| When | When a phone leaves | Phone |
| When | When a phone is swung | Phone, Strength 0 to 1. Once for each flick |
| When | When a phone is shaken | Phone. Three quick jolts |
| When | When a phone throws | Phone, Power 0 to 1, Angle (degrees above level), Aim (degrees right). Hold A, swing, let go |
| When | When a phone button is pressed / let go | Phone. Name the button: A, B, X, Y, Start, Up... |
| Do | Buzz phone | Strength 0 to 1, Seconds (up to 2). Android phones buzz; iPhones can't be buzzed by a web page |
| Do | Recentre phone | Makes the way it is held now straight ahead |
| Value | Phone tilt | Move (the lean times Speed for one step), Left-right, Away-toward, each -1 to 1 |
| Value | Phone twist | Turned like a key: right up to 1, left down to -1 |
| Value | Phone turn | Turned right or left like turning your head: -1 to 1 for 90 degrees, and the degrees |
| Value | Phone pointer | X and Y, 0 to 1 across and up; 0.5 is the middle |
| Value | Phone swing speed | How fast it spins now, 0 to 1, and Swinging |
| Value | Phone stick | The left stick on the phone's screen: Move, Left-right, Up-down |
| Value | Phone button held | Yes while the named button is down |
| Value | Is a phone joined, Phones joined | Yes or no; how many |

**Tilt to roll** is three boxes: **Every step** into **Move**, with **Phone tilt**'s Move linked to
Move's By. Speed is in metres a second (5 to start).

### Twist and turn

Drop Motion's Unity package uses "twist" for two movements, which is how a key twist once did
nothing in its pointer sample. Here each has its own box:

- **Phone twist** is turning the phone like a key in a lock. Held upright, this is the same
  movement of the hand as leaning it, so it reads the same number as Phone tilt's Left-right.
- **Phone turn** is turning to face left or right, like turning your head. It also moves the
  pointer across.

## Learn by making games

Help > What do you want to make? > **Phone mini games: tilt and twist** and
**Phone mini games: swing and point** build four small games from an empty
scene with only these boxes and Logic (tilt takes three short guides,
twist five, swing three and point six, one window a step): tilt a marble,
twist a safe open, swing to ring a bell, and point to pop targets
(docs/GUIDES.md).

## Pretend phones

**Add a pretend phone** puts one in the first free number. Its sliders lean, tip and turn it; its
buttons make it swing, shake, throw (holding A) or hold A. Rules can't tell it from a real phone.

## In C#

The same words as the boxes (docs/CSHARP.md): `Phone(1).LeftRight`, `Phone(1).TiltMove(5f)`,
`Phone(1).Twist`, `Phone(1).PointerX`, `Phone(1).Held("A")`, `PhonesJoined`, `BuzzPhone(1, 1f, 0.2f)`,
`RecentrePhone(1)`, and methods such as `void WhenPhoneSwung(int phone, float strength)`. Show as
C# writes Phones boxes this way.

## Tuning

The thresholds are Drop Motion's own (`tf_motion::Tuning`): a full tilt is 30 degrees with a 3
degree still zone; the pointer spans 40 degrees across and 25 up; a swing starts at 400 degrees a
second and is full strength at 1200; a shake is 3 jolts of 1.2 g in 0.6 seconds; a full turn is 90
degrees; a full-power throw spins at 1500 degrees a second.

## Checked so far

Tests: Drop Motion's Unity cases give the same numbers here (held still, nose up, full tilt, still
zone, turning, one flick is one swing, shake and not a shake, tuning, upright and sideways holds,
centring, the throw); the feed's messages and buzz; a swing between two steps counts once;
buttons, joining and leaving; pretend phones lean, tip, turn, swing, shake and throw; in Play
mode a tilted phone rolls a ball the way it leans; swings, throws, buttons and values reach the
rules; a wrong phone number pauses play and says why; Show as C# writes the Phones boxes, and a
phone graph and its C# move a thing the same, step by step. Not checked: real phones through
Drop Motion's runtime (needs Windows and a phone), and the Phones section on screen.
