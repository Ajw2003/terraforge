# Build your game: a game anyone can run, made by Terra Forge

Ask (Eden, 2026-12-20): the "Build a small game" guides should end with a real game. Picked 2b in
the guides plan (docs/design/2026-12-20-guides-in-terra-forge-design.md): design and build a
standalone game player first, then the path ends with "Build your game".

Status: Eden (2026-12-20): "3a first b later. 4a first 4b later". Built as 3a and 4a; 3b (a separate smaller player) and 4b (building for all three computers) are later work, listed in section 9.

## 1. What exists today

- Play mode runs the scene as a game inside the editor: `crates/tf_play` (physics world, player,
  no window or graphics) driven by `apps/terraforge/src/play.rs`, drawn by the editor's 3D view
  (`viewport.rs`), with game rules from `tf_logic`, C# from `tf_csharp`, screens from `tf_ui`
  drawn by `game_ui/`, and sound from `sound/`.
- The play mode design kept `tf_play` free of editor code "so a standalone player can use it
  later" (section 8). Issue 55 is uploading to Steam and itch.io, which needs a build first.
- A `.tfscene` file already holds everything a game needs: ground, models, placed objects with
  copies of their model files, the character, Logic and C# behaviours, screens, every sound file,
  materials, textures, look and weather (docs/PROJECT-FILES.md).
- Terra Forge itself is small: 12 MB (Windows installer), 17 MB (Mac), 16 MB (Linux AppImage) for
  0.8.5. Releases build Windows x64, Mac arm64 and Linux x64.
- C# scripts are built with the .NET 10 SDK on the user's computer and run in a program of their
  own beside Terra Forge.

## 2. What you see

![The Build tab](guides-in-terra-forge/3-build-tab.png)

**File > Build your game...** (and a **Build** tab beside Guide and Performance at the top of the
right column) has:

- **Game name** and **Icon** (a PNG): the window title, the program's file name and its icon.
- **For**: the computer to build for (choice 4).
- **Opens**: full screen or in a window. **The player**: First-person, Third-person or Free
  camera, starting from the choice next to Play. **Detail**: Simple or Full.
- **Before you build**: the checks you already have, in one list with Fine, Close or Over: Logic's
  Things to fix, Menus and HUD's Things to check, a screen shown at start, the Performance budget
  for the target, and whether C# needs .NET. Close or Over never stops a build. No screen shown
  at start asks once ("The game will start straight into play. Build anyway?").
- **Build game** picks a folder the first time (`builds/<game name>` beside the scene by
  default), builds, and says where and how big. Undo has nothing to undo: building changes nothing
  in the scene. The settings are saved in the scene (a `build/settings.json` section) and changing
  them is undoable like any setting.
- **Play the built game** starts the built program itself, so you test what you would hand on.
- **Open the folder**.

## 3. What Build game makes, and how it runs

![What Build game makes](guides-in-terra-forge/4-what-build-makes.png)

A folder:

- `Coin hunt.exe` (Windows), `Coin hunt.app` (Mac) or `Coin hunt.AppImage` (Linux): Terra Forge's
  own program, copied and renamed, with your icon (choice 3).
- `game.tfgame`: the scene, written with the same writer and format as `.tfscene`, plus
  `build/settings.json`. On Mac it goes inside the .app, so the game is one thing to hand on.
- `scripts/`, only when the scene has C# behaviours: `dotnet publish --self-contained` for that
  computer, so players never install .NET. About 70 MB; games with only Logic graphs skip it.

When the program starts and finds `game.tfgame` beside it, it runs in **game mode**:

- A window named for the game, full screen or windowed as built, with a short loading picture
  while the scene opens.
- Play starts by itself. Screens ticked Shown at start show (your Main menu).
- None of the editor is built: no top bar, panels, menus, tool shelf, guides, autosave, updater,
  first-run picker or "Where you left off". Editor keys do nothing.
- **Esc** shows your screen named Pause if there is one, otherwise a small built-in one with
  Resume and Quit. A Quit button, Stop play from the rules, or closing the window ends the game.
  F11 switches full screen.
- The game keeps its own small settings file (window size, volume, text size from your Settings
  screen) in the computer's usual place for app settings, under the game's name.
- A damaged or missing `game.tfgame` shows one plain message and a Quit button.

Why game mode in the same program (choice 3a): every part of Play (drawing, physics, rules, C#,
screens, sound, the character) already works there, so a built game plays exactly as Play did,
and every fix to Play fixes built games too. The editor parts never run.

## 4. Not in the first version

- Phones with Drop Motion: a game that uses phone boxes builds, and Before you build says players
  can't join with a phone yet, because joining needs the editor's join panel.
- Saving a player's progress between runs: Logic has no box for it yet.
- Signing: built games aren't signed with a developer's certificate, so Windows shows "Windows
  protected your PC" (More info, Run anyway) and Mac asks the player to right-click and Open. The
  Build tab says so under Build game. The Mac .app is signed for the computer it runs on (ad hoc),
  which Apple Silicon needs to start it at all.
- Uploading to Steam or itch.io (issue 55); this gives that issue its build.

## 5. Choices

3. **What the game program is.**
   - a. *(suggested)* Terra Forge's own program in game mode, as above. Why: built games behave
     exactly like Play, it's the smaller piece of work, and a game is about 15 MB plus the scene.
     The game file holds editor code that never runs and can't be reached.
   - b. A separate, smaller player program built from shared parts. Cleaner and a few MB smaller,
     but drawing, Play, Menus and HUD and sound have to move out of the editor first, which is
     much more work before the first game builds, and leaves two programs to keep in step. It can
     still come later: `game.tfgame` stays the same.
4. **Which computers you can build for.**
   - a. *(suggested)* The computer you're on, to start with: Windows builds a Windows game, a Mac a
     Mac game, Linux a Linux game. Why: Terra Forge copies itself, so nothing is downloaded, and a
     Mac game is best made on a Mac, where it can be signed.
   - b. All three from any computer: Terra Forge downloads the other computers' programs from the
     same GitHub release the first time (about 15 MB each, checked against the release). Needs the
     internet once, and a Mac game made on Windows or Linux gives Mac players a stronger warning.

Choice 1 from the guides plan is answered: 1a plus Destroy (Hide, Show, Play a sound, Destroy).

## 6. The guides

"A small game" gets a 10th guide, **Build your game**: Open File > Build your game; Name it and
pick an icon; Read Before you build; Press Build game; Play the built game. The path is 10 guides,
46 steps (guides plan, picture 2).

## 7. How it gets checked

- `game.tfgame` write and read: everything Play uses comes back the same (tests beside
  `project/tests.rs`).
- The app tester (docs/TESTING.md) starts game mode on a built Coin hunt: no editor panel is drawn,
  Play is running, the Main menu shows, Esc shows Pause, Quit ends it.
- A `--check-game <folder>` switch loads a built game, plays 600 steps with no window, and prints
  what happened. The release workflow builds a small sample game on Windows, Mac and Linux and
  runs it, so a release that can't build working games fails.
- Here: build Coin hunt on Linux, run it under the virtual screen, and put screenshots in the PR.
  Windows and Mac built games are checked by the release workflow, not by hand.
- docs/BUILD-GAME.md (new), docs/PROJECT-FILES.md, docs/GUIDES.md, the Glossary, Keyboard
  shortcuts (F11 in games) and CHANGELOG.md.

## 8. Build steps

1. `game.tfgame` writer and reader, `build/settings.json` section, Build tab with Before you build.
2. Game mode: start-up check, a game-only frame (3D view, screens, pause), its settings file.
3. Copy and rename per computer, the icon, the Mac .app and ad hoc signing, the Linux AppImage.
4. C# publish when the scene has scripts.
5. `--check-game`, the release workflow check, the Build your game guide and the path.

## 9. Later (Eden, 2026-12-20)

- **3b: a separate, smaller player program**, once drawing, Play, Menus and HUD and sound live in
  shared parts. `game.tfgame` stays the same, so games built now still open.
- **4b: build for all three computers from any one**, downloading the other computers' programs
  from the same GitHub release the first time, checked against it.
- The program file's own icon (Windows .exe resources, the Mac .icns, the AppImage's icon). The
  first version sets the window and taskbar icon only.
- Players joining with a phone, and saving a player's progress.
