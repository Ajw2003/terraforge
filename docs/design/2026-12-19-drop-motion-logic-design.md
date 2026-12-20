# Design: Drop Motion in the Logic graph
Date: 2026-12-19. Mode: standard. Size: small. Status: approved by the owner on 2026-12-19 ("Runtime first"). Built: docs/MOTION.md.

Builds on: `2026-12-19-motion-and-multiplayer-design.md` (approved; this is the first slice of its build step 2) and `2026-12-19-logic-graph-design.md`.

![How a phone's movement reaches a Logic graph box](2026-12-19-drop-motion-logic.svg)

## 1 Intent
Asked by the owner on 2026-12-19: "get the drop motion integration in and functional such that it can be used in the logic graph. I want to be able to do things with tilt, twist, and swing motions as well as pointer motion like in the samples drop motion has on its most recent branch."

Success: with Drop Motion running on a Windows PC, a phone joins by QR code, and in Play mode a three-box rule (Every step, Phone tilt, Move) rolls a ball; a When a phone is swung rule makes something jump by the swing's strength; a dot follows Phone pointer and turns with Phone twist, as in Drop Motion's cube, pointer and stone samples.

The samples it matches are on Drop Motion's newest branch, `claude/project-thread-xjz7u9` (14 Dec): `unity/com.dropmotion/Samples/CubeAndPointer` (tilt, turn, swing, shake, pointer, twist, recentre) and `Samples/StoneSkip` (hold A, swing, let go to throw, aimed by pointing).

## 2 Goals and non-goals
Goals:
- Tilt, twist, turn, pointer, swing, shake and throw from up to 8 phones, as boxes on a new **Phones** shelf, and the same in C#.
- The same numbers as Drop Motion's Unity package for the same phone movement, so a game feels the same in both.
- Building rules without a phone in hand: pretend phones, moved with sliders while playing.

Non-goals (this slice): Terra Forge's own relay, hotspot and certificate (motion design build step 2's other half); phone layouts made in Terra Forge; Mac and Linux phones; online play; the Motion game template and lessons.

## 3 Decisions, each with why

**D1. Phones arrive through Drop Motion's runtime first.** Terra Forge connects to the runtime's `/game` feed (`ws://127.0.0.1:8780/game`, loopback only), the same feed the Unity package reads. A **Start phones** button starts the runtime from a Drop Motion folder chosen once (its `tools/launch.ps1`, as the Unity package does), or uses it if it's already running.
- Why: the runtime already does the hard, hardware-bound part (hotspot, HTTPS certificate, QR join, 8 seats, iPhone and Android quirks) and is proven on real phones. Rewriting it in Rust first would delay the part asked for (the Logic graph) by weeks, and that part can't be tested in CI without real phones. It also leaves the licence question for an open-source core (issue #45) for later, because no relay code is copied.
- The motion design's plan to move the relay into Rust still stands. Everything after the feed sits behind one `PhoneSource` interface, so Terra Forge's own relay replaces the feed later without changing a box.
- Cost: phones work on Windows only until that relay exists, and players need Drop Motion's runtime installed.

**D2. The gesture maths moves into Rust, in a new crate `crates/tf_motion`.** It ports `MotionGestures.cs` (tilt, pointer, turn, swing and its strength, shake), the centring in `DropMotionPlayer.cs` (your hold is straight ahead, in your own frame, upright or sideways) and `ThrowDetector` from the stone sample. Same thresholds as `MotionTuning`.
- Why: the runtime passes raw sensor numbers through on purpose ("the engine plugin owns the one conversion"), so each engine does this maths. In Rust it runs in tests with recorded numbers, and the Unity tests' numbers become Terra Forge's tests, which is how "the same numbers as Unity" gets checked.
- The one basis change from the phone's axes to Terra Forge's (y up, forward is -z) lives in one function, the rule Drop Motion keeps ("a mirrored rotation is fixed here, never at a call site").

**D3. Twist means turning a key; Turn means turning your head.** Drop Motion has two meanings: `MotionGestures.Twist` is the left and right turn, but the pointer sample reads a key twist as the roll about where the phone points, after the owner's test-10 note ("a key twist never moved it"). Terra Forge gives each its own box so both work: **Phone twist** (roll, -1 to 1) and **Phone turn** (left and right, -1 to 1, and in degrees).
- Why: one word with two meanings is how the test-10 bug happened.

**D4. Boxes on a new Phones shelf, each with a Phone number 1 to 8.**

| Kind | Boxes |
|---|---|
| When | When a phone joins, When a phone leaves, When a phone is swung (Strength), When a phone is shaken, When a phone throws (Power, Angle, Aim), When a phone button is pressed, When a phone button is let go |
| Values | Phone tilt (Tilt as a position, plus Left-right and Away-toward numbers), Phone twist, Phone turn, Phone pointer (X and Y, 0 to 1), Phone swing speed, Phone stick, Phone button held, Is a phone joined, Phones joined |
| Do | Buzz phone (strength, seconds), Recentre phone |

- Why a shelf of its own: the shelf lists boxes by group, so everything to do with phones is in one place to find.
- Why Tilt is also a position: it plugs straight into Move or Push, so tilt-to-roll is three boxes (the diagram's example).
- Why a Phone number, not "the player": players (tf_input, motion design build step 1) don't exist yet. Phone 1 to 8 matches the seats the phones show. When players arrive, a Player's phone box can feed these.
- Events give the phone's number on a Phone pin, so one rule can serve every phone.
- Every box gets a C# name (`WhenPhoneSwung(int phone, float strength)`, `Phone(1).Tilt`, `BuzzPhone(1, 1f, 0.2f)`), so Show as C# and C# scripts work, as the repo requires of every box.

**D5. A Phones panel in Play mode.** Start phones, the two join QR codes (the hotspot's Wi-Fi and the controller page, from the runtime's `/api/join`), each joined phone with its colour, and its live tilt, twist, turn, pointer and swing as bars.
- Why: you can see what the phone is sending before blaming a rule, which is the fastest way to tune a game.
- Pretend phones live here too: tick **Pretend phone**, then drag its tilt, twist, turn and pointer sliders, and press Swing or Shake. Rules can be built and checked with no phone, and the tests use the same pretend phones.

**D6. Read once per step.** Phone readings arrive up to 200 times a second on a background thread. At the start of each of Play mode's 60 steps, the newest reading per phone is taken, and swings, shakes, throws and button presses since the last step become that step's events. A swing that starts and ends between two steps still counts once.
- Why: rules already run at fixed steps in a fixed order so the same input gives the same game. Reading phones once per step keeps that true.

## 4 Where it touches shared files
New: `crates/tf_motion` (everything in D1, D2, D6), `crates/tf_logic/src/phones.rs` (what the boxes do), `apps/terraforge/src/phones_ui.rs` (the panel), `docs/MOTION.md`, `docs/engine/motion.md`.

Unavoidable small additions to files the open Game UI pull request #88 also changes: `crates/tf_logic/src/vocab.rs` (the new boxes and the Phones group), `run.rs` (one line per box kind sending it to `phones.rs`), `csharp.rs`, `scripts.rs`, `crates/tf_csharp/src/host.rs`, and `scripting/TerraForge.Scripting/TerraForge.cs` and `Host.cs` (phone readings for C#). Every box touches these five places by the engine guide's own steps (docs/engine/logic.md, "Add a new box"). To keep the clash small, each file gets only list entries and one-line calls, with the work in the new files. This branch starts from main; whichever of #88 and this lands second takes the other's list entries in a merge.

Also `apps/terraforge/src/play.rs` (one line to show the Phones panel) and the workspace `Cargo.toml` (the new crate, and `tungstenite` for the feed and `qrcode` for the join codes, both MIT or Apache-2.0).

## 5 Done tests
- Recorded readings give the same tilt, pointer, turn, swing strength, shake and throw as `MotionGestures.cs` and `ThrowDetector` for the same numbers (the cases in Drop Motion's Unity tests).
- Leaning a pretend phone right gives Tilt left-right above 0.6; tipping it away gives Away-toward above 0.6; turning a key right gives Twist above 0.6; turning right gives Turn above 0 and moves Pointer X right; recentre puts all back to the middle.
- A Phone tilt into Move graph rolls a ball the way the phone leans; a swing between two steps fires When a phone is swung once, with its strength.
- The `/game` feed parser reads `HELLO`, `PLAYER_JOINED`, `PLAYER_LEFT`, `MOTION` and `PAD` as the Game feed doc describes, and Buzz phone writes a valid `RUMBLE`.
- Show as C# writes every new box, and a phone graph shown as C# runs the same (skipped without the .NET SDK, as today).
- Not checked by CI: real phones through the real runtime (needs Windows and a phone). Reported as not checked.

## 6 Build steps
1. `tf_motion`: readings, centring, gestures, throw, pretend phones, tests.
2. The `/game` feed and starting the runtime, with Buzz.
3. The Phones boxes in the Logic graph, Show as C#, the C# side.
4. The Phones panel in Play mode.
5. Docs (MOTION.md, the engine guide page, LOGIC.md's table), release note, pull request.

## 7 For the owner to decide
Go ahead with D1: phones through Drop Motion's runtime now (Windows), with Terra Forge's own relay later behind the same interface? The alternative is building the Rust relay first, which keeps the motion design's order but puts the Logic graph boxes weeks behind and can't be tested here without real phones.
