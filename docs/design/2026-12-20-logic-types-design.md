# Design: Logic with real C# types, fields and locals, and a searchable box list
Date: 2026-12-20. Mode: standard. Size: full. Status: approved by the owner on 2026-12-20, keeping `Position` and `Thing` (choice 1). Slice 1 built; section 10 says where it differs.

Builds on: `2026-12-19-logic-graph-design.md` (the Logic graph, Show as C#, C# scripting),
the engine guide (`docs/engine/logic.md`), Menus and HUD (`docs/GAME-UI.md`, in v0.8.0).
Stays compatible with: Drop Motion (PR 97, Phones shelf), guided tutorials (PR 99), the Show me walkthroughs design.

Pictures: `docs/design/logic-types/1-types.png`, `2-box-list.png`, `3-fields-and-locals.png`.

## 1 What the owner asked
"Variables also need other variables and should be named their C# names, i.e. float, double, bool, etc.
Lists are also required and so are arrays, all the building blocks of C# and Unity must exist here as
logic but by names that make sense here. A variable is not just a number, it is a temporary value
declared inside a function that exists only there. We cannot go against what is taught in normal C#
programming and best practices. The logic section needs the categories to be collapsible and searchable,
same rules as everything else, and each piece needs an explanation you can view by hovering of what it
does and where to use it."

Success: someone who learns C# from the Logic graph can write the same thing in C# or Unity and it
means the same: the same types, the same scope rules, the same results, line for line in Show as C#.

## 2 What Logic has now, against C# and Unity

| C# / Unity building block | Logic today (v0.8.0) | Gap |
|---|---|---|
| Types `int`, `float`, `double`, `bool`, `string`, `char` | Five kinds: Number (a `float`), Yes or no, Text, Position, Thing | No `int`, `double`, `char`; kinds shown by plain names, not C# names |
| Unity `Vector3`, `Vector2`, `Quaternion`, `Color`, `GameObject` | Position (C# `Position`), Thing (C# `Thing`) | Names differ from Unity; no `Vector2`, `Quaternion`, `Color` |
| Fields (class-level, live as long as the object) | "Variables": numbers only, made by name the first time a Set variable box runs, one set for each copy | Not declared, no type, no starting value, not private or public. Show as C# writes `Vars["score"]`, a dictionary, not a field |
| Local variables (declared inside a method, live only there) | None | Missing. This is the one the owner named |
| Parameters | When boxes give `seconds` and `other` | Fine; not shown as parameters |
| Constants (`const`) | None | Missing |
| Loop counter (`for (int i ...)`) | Repeat writes `for (int i...)` in C# but the graph can't read `i` | `i` missing on the box |
| `List<T>`, arrays `T[]`, `foreach` | None | Missing |
| `while`, `break`, `continue`, `else if`, `switch`, `return` | If, Repeat, Wait | Missing |
| Operators `+ - * / %`, `== != < <= > >=`, `&& || !`, `?:`, `+= -= ++ --` | Add, Take away, Times, Divide, Is more, Is less, Is the same as (numbers only), Not, And, Or, Change variable | No `%`, `!=`, `<=`, `>=`, `?:`, `-=`, `++`; Is the same as only compares numbers |
| Integer division, divide by zero | "Dividing by 0 gives 0" | Goes against C#: `7 / 2` is 3 for ints; `1f / 0` is Infinity; `1 / 0` on ints stops with an error |
| Casts and conversions `(int)`, `ToString()`, `int.Parse` | None | Missing |
| `Mathf`, string methods, `Vector3` methods, `Time`, `Debug.Log` | Distance, Random, Seconds played | Mostly missing |
| Your own methods with parameters and a return value; `enum`, `struct` | None | Missing |
| Type checking on links | A mismatched link is allowed and flagged; the box uses a stand-in | Should follow C#'s conversion rules |

The Add a box list today: five groups that fold (When, Do, Decide and wait, Values, Variables; PR 97 adds
Phones), When and Do open, each button with a hover note "what it does. In C#: name." No search, and
no "where to use it".

## 3 Decisions, with the reasons

### 3.1 Types show their C# names
Pins, fields, locals and the Inspector show `int`, `float`, `double`, `bool`, `string`, `char`,
`Vector3`, `GameObject`, `List<int>`, `int[]`. The hover note gives the plain words ("float: a number
with a decimal point, Unity's usual number"). See picture 1.

Why: the owner asked for C# names, and the type is the one word that must be the same in the graph and
in C#. Box titles keep plain words ("Move", "Set position") because those name an action, and the owner
asked for names that make sense here. Each type keeps a colour; lists and arrays get their own pin shape
(three bars, a grid), so colour is never the only sign (interface rule 12).

### 3.2 Three kinds of variable, as in C#
See picture 3.
- **Field**: belongs to the behaviour; one set for each copy of the thing; made when play starts with its
  starting value; kept until play stops. Listed under Variables, "On this behaviour", with a name, a type,
  a starting value and two ticks: **Public** (other rules and screens can read it) and **Show in
  Inspector** (each copy can have its own starting value). C#: `public float score = 0f;`,
  `private float speed = 2f;`.
- **Local variable**: a box in a chain. It exists from that box to the end of its block (the chain, a
  Yes or No branch, a loop's Each time) and is gone when the chain finishes. C#:
  `float distance = Vector3.Distance(a, b);` inside the method.
- **Constant**: a field that never changes. C#: `const float Reach = 3f;`.
- Parameters (Every step's `seconds`, When something enters' `other`) and Repeat's new `i` are shown in
  the list as what they are, read-only.

Why: this is exactly what C# teaches: where you declare a variable decides how long it lives and who can
see it. Today's named numbers behave like fields already (they last while playing, one set per copy),
so they become fields; locals are new. Fields are private unless ticked Public, because private by
default is C# and Unity best practice.

### 3.3 Scope is checked like the C# compiler does
- A local can be used only by boxes after its Local variable box, in the same block or a block inside
  it. Using it elsewhere is a Things to fix line in plain words: "distance only exists in Every step.
  Make it a field to share it." Play doesn't start with it, as C# wouldn't compile.
- Names follow C#: letters, digits and `_`, not starting with a digit, not a C# keyword, no two with the
  same name in one scope. A local may share a field's name (it hides the field, as in C#), with a hint.
- The usual naming style is a hint, not a rule: camelCase for fields and locals, PascalCase for
  constants.

Why: if the graph allowed what C# forbids, Show as C# would print code that doesn't compile, and the
graph would teach the wrong thing.

### 3.4 Links follow C#'s conversion rules
- `int` goes into `float` or `double`, and `float` into `double`, by itself (as C# does).
- `float` into `int`, a number into `string`, and the like need a Convert box. The link shows red and
  Things to fix offers the right box with one press: "A float can't go into an int without saying how.
  Add Round down (int)?"
- Math boxes take their type from what's linked, as C# does: `int + int` is `int`, `int + float` is
  `float`, `string + anything` joins text. Is the same as compares any two values of one type.
- Division follows C#: `7 / 2` on ints is 3, `1f / 0f` is Infinity, an int divided by 0 pauses play with
  the error C# gives.

Why: "we cannot go against what is taught in normal C#". The current "dividing by 0 gives 0" is the one
place Logic and C# give different answers today.

### 3.5 Terra Forge's own C# types take Unity's names
In Show as C# and in C# scripts, `Position` becomes `Vector3` (with `x`, `y`, `z`, `Vector3.up` and so
on) and `Thing` becomes `GameObject`. Old scripts keep working: `Position` and `Thing` stay as old names
that turn into the new ones by themselves, with a warning that says the new name. `[SerializeField]`
works like `[Tweak]`. This is choice 1 in section 9.

Why: the owner asked for the building blocks of Unity, and these are the two types every Unity script
uses. Learning `Position` here and finding `Vector3` in Unity is the drift the owner wants gone.

### 3.6 The box list: folded, searchable, a note on every box
See picture 2.
- **Search** at the top, with the Library's rule: a box shows when every word you type is in its title,
  its C# words, its note or its group, in any order and any case. So "list add", "+=", "Mathf" and
  "float" all work. Groups with matches open, the rest hide, and a line says "8 boxes in 5 groups".
  Clear (or Esc in the box) brings the groups back folded the way you left them.
- **Folded groups** with a count. Only When starts open, because every chain starts there. Each group's
  header has a hover note on what's inside.
- **Hover note on every box**, in the list and on the canvas: the title, what it does, **Where to use it**,
  and the exact C# line. New words (field, local variable, scope, cast, list, array, int, float, double,
  char, constant, parameter) go in the Glossary, so the note gets its "In the Glossary" line.
- **Variables** shows the fields and the locals in scope of the picked box at the top, each with Get and
  Set, then the Local variable, Constant, Set variable, Change variable boxes.

Why: with all of C#'s building blocks there will be 100 or more boxes; folding and search keep that
quick. Using the Library's search rule means one habit works everywhere ("same rules as everything
else"), and every control already gets a hover note through `.note()` (interface rule 4).

### 3.7 Set variable and Change variable stay, and declare for you
The boxes keep their names, so the HUD hints, PR 99's guides and the Show me walkthroughs still read
right. Naming one with a name no field has adds a `public float` field of that name, with a Status bar
line ("Added the field Score (float) to these rules") and one undo step. Change its type in the
Variables list.

Why: C# needs a declaration, and this makes one without making a beginner stop to declare first. The
field is public because screens read it.

### 3.8 Event method names stay as they are
`WhenPlayStarts`, `EveryStep(float seconds)` and the rest stay, as decided on 2026-12-19 (decisions log,
"Terra Forge runs games itself"). They are normal C# methods; only the names are Terra Forge's. Unity's
names (`Start`, `Update`, `OnTriggerEnter`) can come later as a separate choice; they aren't needed for
C# types and scope to be right.

## 4 Groups and boxes, by slice
Boxes marked (new). Existing boxes keep their saved names.

| Group | Slice 1 | Slice 2 | Slice 3 |
|---|---|---|---|
| When | unchanged | | |
| Do | unchanged; pins take the new types | | Write to the log (`Debug.Log`) |
| Decide and repeat | If, Repeat (gains `i : int`), Wait | While, For each, Break, Continue, Else if | Switch |
| Variables | Variable, Set variable, Change variable (`+=`), Local variable, Constant, Take from it (`-=`), Count up (`++`), Count down (`--`) (new) | | |
| Values | `int`, `float`, `double`, `bool`, `string`, `char`, Vector3 (Position box), `null` | | `Vector2`, `Quaternion`, `Color` |
| Math | Add, Take away, Times, Divide, Remainder `%` (new), Negative `-x` (new) | | `Mathf`: Abs, Min, Max, Clamp, Round, Floor, Ceil, Sqrt, Pow, Sin, Cos, Lerp, PI |
| Compare and logic | Is the same as (any type), Is not the same as `!=`, Is more than, Is less than, At least `>=`, At most `<=`, Not, And, Or, Pick one `?:` (new) | | |
| Text | Join (`+`), Text with values (`$"…"`) | | Length, ToUpper, ToLower, Contains, Replace, Substring |
| Convert | Round down `(int)`, To float `(float)`, To double, To text `ToString()`, Read a number from text `int.Parse` / `float.Parse`, Round to int `Mathf.RoundToInt` | | |
| Lists | | New list, Add, Insert, Remove, Remove at, Clear, Count, Get item `[i]`, Set item, Contains, Index of | Sort, Reverse |
| Arrays | | New array, Length, Get item `[i]`, Set item | |
| Things | This thing, The player, Position of, Is the player (pins become `GameObject`) | | Find by name, Make a copy (`Instantiate`), Remove (`Destroy`), Show or hide (`SetActive`) |
| Vectors | Distance, x / y / z of, Make Vector3 | | Normalized, Magnitude, Dot, Cross, Lerp, Move towards, `Vector3.up` and friends |
| Random and time | Random number, Seconds played | | `Random.Range` for ints, `Time.deltaTime` |
| Messages, timers, screens | unchanged | | |
| Phones (PR 97) | pins take the new types (Stick becomes `Vector2` in slice 3) | | |

Slice 4, after these: your own methods (a box group with parameters and a return value), `enum`,
`struct`, and the question of Unity's event names.

## 5 Old scenes carry over
- Every name used by Variable, Set variable or Change variable boxes in a behaviour becomes a
  `public float` field of that behaviour, starting at 0. The boxes then point at it. The rules run the
  same as before.
- A name that isn't a C# name becomes one: "high score" becomes `highScore`. Screens find variables
  ignoring case, spaces and punctuation, so a HUD bound to "high score" still shows it. The Score and
  Health hints keep working.
- Number pins become `float`, Yes or no `bool`, Text `string`, Position `Vector3`, Thing `GameObject`,
  with the same values.
- C# scripts: `Vars["score"]` keeps working, marked old, with a note to use a field. Screens also read a
  C# behaviour's public `int`, `float` and `bool` fields by name.
- Scenes saved by this version need this version or later to open their Logic, because the file gains
  the new types.
- A test opens a v0.8.0 scene with variables, a HUD and a C# script, plays it, and checks the same
  results and screen values as v0.8.0.

## 6 Where the code changes
- `crates/tf_logic`: `vocab.rs` (types replace `PinKind`'s five kinds, groups, a "where to use it" line
  on every box), `node.rs` (`Value` gains the new types; a box remembers its type and variable),
  new `types.rs` (types, C# names, conversion rules), new `scope.rs` (fields, locals, the scope check),
  new `search.rs` (the box search, tested without UI), `run.rs` (fields per copy, locals per running
  chain, typed maths, C# division), `csharp.rs` (fields, locals, constants, typed literals), `check.rs`
  (type and scope issues).
- `apps/terraforge/src/logic_ui.rs` (box list, Variables list, value editors), `graph_view.rs` (pin
  shapes), `help/glossary.rs`, `game_ui` (finding fields by name), `crates/tf_ui/src/check.rs` (HUD
  hint wording).
- `scripting/TerraForge.Scripting/TerraForge.cs` and `Host.cs` (`Vector3`, `GameObject`,
  `[SerializeField]`, public fields to screens), `crates/tf_csharp`.
- Docs: `docs/LOGIC.md`, `docs/CSHARP.md`, `docs/engine/logic.md`, `docs/GAME-UI.md`, decisions log,
  CHANGELOG, a release note.

Overlap with open work:
- **PR 97 (Drop Motion)** changes `vocab.rs`, `node.rs`, `run.rs`, `csharp.rs`, `scripts.rs`,
  `TerraForge.cs` and `docs/LOGIC.md`, the same files this needs. Its 18 Phones boxes need the new types
  too. So this branch starts from PR 97's branch and merges after it; if PR 97 merges first, it rebases
  on main.
- **PR 99 (guides)** and the **Show me walkthroughs** design name the Set variable and Change variable
  boxes and click them in the Variables group. Those keep their names and stay in Variables (3.7), so no
  change to their files.
- **PR 95, 98** add Glossary words: additive, both kept on merge.

## 7 Slices
1. **Types and scope**: the slice 1 column above, the box list (search, folding, notes), old scenes
   carried over, the C# renames.
2. **Lists and arrays**: List and array types and boxes, For each, While, Break, Continue, Else if.
3. **Unity's library**: Mathf, string methods, Vector2, Quaternion, Color, Vector3 methods, Things
   (Instantiate, Destroy), Debug.Log.
4. **Your own methods**, enums and structs.

Each slice is its own PR with its own tests, built one after another.

## 8 Tests
- Every box: the graph result equals the C# result. Extend `crates/tf_csharp/tests/run.rs`, which
  already plays a graph and its Show as C# side by side, with one graph per group (runs where .NET is
  installed, as now).
- Show as C# compiles for every box (the C# test project builds every generated class).
- Scope: a local used outside its block is flagged; inside is not; the C# compiler agrees (the same
  cases compiled).
- Conversions: each allowed and refused link matches C#'s rules; division and divide by zero match C#.
- Carry-over: a v0.8.0 scene file plays the same and its HUD shows the same values.
- Search: "list add", "+=", "float", "Mathf" find the expected boxes; clearing restores folding.
- Every box has a note, a "where to use it" line and a C# line (a test walks `Op::ALL`).

## 9 Choices for the owner
1. **Unity's names for Terra Forge's own C# types.** Rename `Position` to `Vector3` and `Thing` to
   `GameObject` in Show as C# and scripts, old scripts still working (suggested, 3.5); or keep
   `Position` and `Thing`.
2. **Slice order.** Build slices 1 and 2 one after the other, each its own PR (suggested); or one PR
   with both.

## 14 Slice 4 as built
The owner said "Build it as drawn", so section 13 is built in one PR. Differences and details:
- **The Inspector has three sections**, Methods, Enums and Structs, under Fields. Add a method
  makes its Method box on the canvas too. Call, Return and Method pick their method from a list
  rather than a typed name, so a typo can't make a second method.
- **Call's result** is a pin named Result; Show as C# names its variable after the method
  (`bonusResult`), numbered if a method is called twice in one block.
- **Too deep** is 200 calls inside one another, far below .NET's own limit, so a method that never
  stops calling itself stops play at once and says `StackOverflowException`.
- **Wait inside a method** is a Thing to fix: in C# it would need the method to be `async`, which
  section 13 didn't draw.
- **An enum or struct is deleted only when nothing uses it**, so nothing is left with a type that
  no longer exists.
- Setting a field of a list item (C#'s CS1612) has no box yet: Set field works on a variable, so
  the mistake can't be made.
- Screenshots: `logic-types/app-methods.png` (a method with two parameters, its Call and Return, and the Methods section) and `app-enums-structs.png` (a Switch on an enum field, and the Enums and Structs sections).

## 13 Slice 4 design: your own methods, enums and structs
Picture: `logic-types/4-methods-enums-structs.png`. Approved by the owner ("Build it as drawn").

**Methods.** A **Method** box starts its own chain, the way a When box does, and its title is the
method's C# line, like `int Bonus(int score, float times)`. Its parameters come out as pins that
live only in its chain, as an event's values do. A **Return** box ends the chain with the value
(`return x;`); a `void` method needs none. A **Call** box runs a method: one input per parameter,
Then, and a Result pin for a method that gives something back, which the boxes after it can use
(C# writes `int bonus = Bonus(10, 1.5f);`). Methods are listed under **Methods** in the Inspector,
like Fields: name, parameters with their types, and the type it gives back. A method calling
itself works, and too deep a chain of calls stops play with C#'s StackOverflowException wording.
Why a box that starts a chain: event methods already are chains, so one idea covers both, and
nothing new is needed on the canvas.

**Enums and Switch.** Enums are listed under **Enums** in the Inspector (`enum Weapon { Sword,
Bow, Wand }`) and become a type for fields, locals, lists and pins. An enum value box gives
`Weapon.Bow`. **Switch** (left from slice 3) has one Then for each case and a default, and works on
`int`, `string`, `char` and enums, as C#'s `switch` does.

**Structs.** Structs are listed under **Structs** in the Inspector: a name and fields with types.
A **new** box makes one from its fields, a **Fields of** box reads them, and **Set field** changes
one on a variable (`boss.health -= 10;`). A struct is copied when it is set, as in C#; setting a
field of a list item is a Thing to fix, because C# refuses it too (CS1612).

**What changes underneath.** Boxes get pins from their method, enum or struct, not only from the
fixed word list, and types gain names the behaviour defines. Old scenes are untouched: nothing
that exists changes its pins.

**Choice for the owner.** Build all three in one PR (recommended: they share the change
underneath), or methods first.

## 12 Slice 3 as built
Built: Mathf (a group of its own), Vector2, Color, Length of, Direction of, Dot, Cross, string
methods, Text with values, Sort, Reverse and Write to the log (`Debug.Log`). Differences from
section 4's Slice 3 column:
- **Vector2 and Color have Unity's member names** (`x`, `magnitude`, `r`, `Color.red`), while
  `Position` keeps Terra Forge's capitals (`X`, `Length`), since the owner chose to keep Position.
  The C# library gains `Position.Normalized`, `Dot`, `Cross`, `Lerp` and `MoveTowards` to match.
- **Lerp and Move towards are one box each** that follow their type, as Abs and Add do, rather
  than a box per type; Show as C# writes `Mathf.Lerp`, `Position.Lerp`, `Vector2.Lerp` or
  `Color.Lerp`.
- **Left for a later slice, because they need the play world to change**: Quaternion (things
  can't be turned by rules yet), the Things boxes (Find by name, Instantiate, Destroy, SetActive),
  setting a thing's colour, `Random.Range` for ints, `Time.deltaTime` (Every step's Seconds is
  the same number) and the Phones Stick as a Vector2 (Phones.cs takes floats).
- Screenshot: `logic-types/app-mathf.png` (the Mathf group found by search, Round's hover note
  with Unity's rounding, and a Color field with its colour and C# line).

## 11 Slice 2 as built
Built as section 4's Slice 2 column, in "Decide and wait", Lists and Arrays. Differences:
- **The type picker has two parts**: one value, List or array, then the C# type, so the list of
  types stays eight long. Boxes in Lists and Arrays follow the list linked in, and **Works in**
  offers only list or only array types for the boxes that need one.
- **Else if is not a box.** An If whose No goes straight to one more If is written `else if`, so a
  chain of choices reads as C# writes it, and no new box was needed.
- **Lists are shared, as C# references are.** Two variables can hold the same list; each thing gets
  its own starting list; a list typed into a box is a new list each time it runs.
- **Errors use C#'s exception names** (out of range, a list changed during For each, a negative
  array length), since those are the words a C# learner will search for.
- **A While has the same 10,000 a step limit as Repeat**, so a While that never stops pauses play
  rather than freezing the editor.
- **Screens don't see list fields**, since a bar or fill-in shows one number.
- Sort and Reverse stay in slice 3, as planned.
- Screenshots of slice 2 in the app: `logic-types/app-list-field.png` (a `List<int>` field with
  two starting items, and Things to fix naming Change variable on a list) and
  `app-search-list.png` (searching "list", with Add to list's hover note and C# line).

## 10 Slice 1 as built
The owner chose to keep `Position` and `Thing` as the C# names (choice 1), so 3.5 is not built:
Terra Forge's C# keeps those two names. Other differences from the sections above:
- **Fields have Public and Constant, not Show in Inspector.** A graph's fields are per behaviour,
  so a tick promising "each copy can differ" would have said more than it did. Private fields are
  written `private float speed = 2f;`, the explicit form of C#'s default.
- **Names the guides click stay.** Group names ("Decide and wait"), box titles, and When and Do
  starting open stay as before, and This thing, The player, Position of, Distance, Random and
  Seconds played stay in Values (no Things, Vectors or Random and time groups yet), because the
  guided tutorials (PR 99) and the Show me walkthroughs click them by name. For the same reason a
  group's count is in its hover note rather than its title, and a box's C# line is in its hover
  note rather than beside its name in the list.
- **Text with values (`$"..."`) is left for slice 3**; Join text covers `"Score: " + score`.
- **Phones boxes keep `float` pins**, since `Phones.cs` takes `float` phone numbers.
- **A link C# would refuse still runs**: play turns the value into the pin's type, as before,
  and Things to fix names the cast C# needs. `Repeat`'s Times takes any number, as `i < times`
  does in C#.
- **Bool text is True and False**, as C#'s `ToString()` writes it (it was yes and no).
- Screenshots of slice 1 in the app: `logic-types/app-search-float.png` (search with a hover
  note), `app-hover-local.png`, `app-groups-folded.png` and `app-fields-and-locals.png` (a field
  and a local in the Variables list and the Inspector).
