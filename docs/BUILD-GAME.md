# Build your game

**File > Build your game...** makes a folder with your game in it that anyone can run, with no
Terra Forge needed. Design: docs/design/2026-12-20-build-your-game-design.md. Code:
`apps/terraforge/src/build_game.rs` (the Build tab and the build), `game_mode.rs` (running a built
game) and `sample_game.rs` (Coin hunt, for the release checks).

## The Build tab

It opens at the top of the right column, beside Guide and Performance.

- **Game name**: the window's title and the program's name. Empty: the scene's name.
- **Icon**: a PNG picture for the game's window and taskbar. The program file keeps Terra
  Forge's icon for now.
- **For**: the computer you are on. A Windows computer builds a Windows game, a Mac a Mac game
  and Linux a Linux game. Building for the other two from one computer comes later.
- **Opens**: full screen or in a window. **The player**: the choice next to Play.
- **Before you build**: Logic's things to fix, the screen shown at start, Menus and HUD's things
  to check, the Performance budget, sounds the rules play, whether C# needs .NET here, and phones.
  Fine, Close or Over: none of them stops a build. With no screen shown at start, Build game asks
  once.
- **Build game** builds on its own thread, so Terra Forge keeps working. **Play the built game**
  starts the program you built. **Open the folder** shows it.

The settings are saved in the scene (`build/settings.json` and `build/icon.png`), and changing
them is one undo step. Building changes nothing in the scene.

## What it makes

`builds/<game name>/` beside the scene (or the folder used last):

| Computer | The game | Its file |
|---|---|---|
| Windows | `<name>.exe` | `game.tfgame` beside it |
| Mac | `<name>.app`, named in its Info.plist and signed for the computer it runs on (ad hoc) | inside it, in `Contents/Resources` |
| Linux | `<name>.AppImage` | `game.tfgame` beside it |

The program is Terra Forge's own (the AppImage it was started from, the .app it is in, or the
.exe), copied and renamed. `game.tfgame` is the scene in the `.tfscene` format
(docs/PROJECT-FILES.md) with one more entry, `build/game.json`: the name, full screen or not, the
player, which Terra Forge built it, the first scene's name, and the C# scripts program when
there is one. Every other scene a Load scene box can reach (docs/LOGIC.md, Levels) goes inside it
too, as `build/levels/<name>.tfscene`. The game's saved values (PlayerPrefs) are kept on the
player's computer in Terra Forge's data folder, under the game's name.

With C# behaviours, `scripts/` holds them built with `dotnet publish --self-contained` for this
computer, so players need no .NET. Building them needs the .NET 10 SDK here, as Play does.

## Game mode

When the program finds a game file (beside it, beside the AppImage, in the .app's Resources, or
given with `--game <file>`), it runs the game instead of the editor:

- The window has the game's name and icon, full screen or 1280 x 720.
- Play starts at once with the player built in. Screens ticked Shown at start show.
- None of the editor is built: no top bar, panels, menus, guides, autosave, updater, first-run
  picker or "Where you left off". Nothing is saved to Terra Forge's settings.
- **Esc** shows the game's screen named Pause if it has one, or a Paused box with Resume and
  Quit. Leaving the window shows Paused too. **F11** switches full screen, **Tab** frees the
  mouse. A Quit button, a Stop play box or closing the window ends the game.
- A game file that can't be read, scripts that don't start, or a mistake in the rules shows one
  box with the reason and Quit.

## Checks

- `terraforge --build-sample-game <folder>` builds Coin hunt with this program.
- `terraforge --check-game <folder or game.tfgame>` plays a built game for ten seconds with no
  window and prints what happened; the exit code is 0 when it played without a mistake.
- The Release workflow does both on Windows, Mac and Linux, and opens Coin hunt on Linux's
  virtual screen.
- Tests: `build_game::tests`, `game_mode::tests`, `sample_game::tests` (Coin hunt can be won and
  lost), and `published_scripts_run_without_the_dotnet_command` in tf_csharp (needs .NET).

## Not yet

- Phones: a game with phone boxes builds, but players can't join with a phone yet.
- Levels with C# scripts: only the first scene's scripts are built into the game.
- Signing with a developer certificate: Windows shows "Windows protected your PC" (More info,
  Run anyway) the first time, and a Mac asks the player to right-click and pick Open. The Build
  tab says so.
- Building for another kind of computer (design choice 4b), a separate smaller player program
  (choice 3b), the program file's own icon, and uploading to Steam or itch.io (issue 55).
