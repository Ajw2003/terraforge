# Design: the engine guide (reading and changing TerraForge without knowing Rust)

Status: approved by the owner on 2026-12-19 ("whatever fits that goal best"). Built in parts.

## 1 The goal

The owner knows C#, not Rust, and wants to change TerraForge's look and how it works on their
own: read any part of the engine, change it, debug it and rebuild it, without asking for help.
"Rust is fine, as long as there is an explanation for everything and an easy way to compare it to
C# or Python, for those who learned in different languages."

Success: someone who knows C# or Python opens the repository, sets up in one sitting, presses F5
to run TerraForge in a debugger, stops on a line in the walker, changes the jump height and sees
the change in Play mode, and can find where any feature lives from the guide.

## 2 What was considered

- **Move the game logic into C#** (an editable C# layer over the Rust engine). Turned down: logic
  split across two languages and two programs is harder to debug alone, and it would cover only
  the game rules, not the interface or the physics, which the owner also wants to change.
- **An in-app code viewer** with a Rebuild button. Later, perhaps: it needs the source shipped
  with the app and Rust installed, and it is best built on top of the guide's explanations.
- **Comments only.** The code is already well commented (all but 40 of 327 files start with a
  note); what is missing is the bridge from C# and Python, and comments are the wrong place for
  side-by-side comparisons.
- **Chosen: a guide beside the code, a ready debugging setup, and the look in a file.**

## 3 What it is

1. **Ready to debug.** A `.vscode/` folder: the recommended extensions (rust-analyzer for
   go-to-definition and hover help, CodeLLDB for the debugger), run and debug settings for the app,
   one crate's tests and the test under the cursor, and tasks for the same checks GitHub runs.
2. **`docs/engine/`**: where to start, a map of every crate, a "Rust for C# and Python people"
   page that uses TerraForge's own code for every example, a debugging page, and one page per part
   of the engine. Each part's page has: what it does, a table of its files, how one step or frame
   flows through it, its main types in Rust, C# and Python side by side, "to change X, open Y"
   recipes, and the tests that cover it.
3. **A test that keeps the guide true.** Every file path the guide names must exist, and every
   crate must be on the map, so the guide can't quietly go stale.
4. **The look in a file** (part 2). The interface's colours, spacing and text sizes move from
   `apps/terraforge/src/theme.rs` into a plain file that TerraForge reloads while it runs.

## 4 Parts

1. The debugging setup, the start page and map, Rust for C# and Python people, debugging, and the
   pages for Play mode, physics, and Logic with C# scripts.
2. The interface (`apps/terraforge`): how the app, modes and panels fit together, how egui's
   immediate-mode drawing compares to WinForms, WPF and Unity's IMGUI, and the look in a file.
3. Everything else: terrain, rendering, materials, models, characters, effects, the timeline,
   export and the rest, a page each.

## 5 Rules for the guide

- Plain words, short sentences, as in the rest of `docs/`.
- Every code example comes from TerraForge itself, with the file it came from.
- Examples are shortened, never changed in meaning. The C# and Python next to them do the same
  thing, written the way a C# or Python programmer would write it, not word for word.
- A guide page names its source files and changes with them, like the other notes in `docs/`.
