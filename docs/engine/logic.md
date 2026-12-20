# Logic and C# scripts: the boxes, running rules, Show as C#, and scripts

What Logic mode and C# scripts do for the person using them is in docs/LOGIC.md and
docs/CSHARP.md. This page is how the code does it and how to change it. Read
[Rust for C# and Python people](RUST-FOR-CSHARP-AND-PYTHON.md) first if Rust is new.

## Where it lives

| File | What's in it | In C# terms |
|---|---|---|
| `crates/tf_logic/src/vocab.rs` | `Op` (every kind of box), `Word` (each box's title, C# name, group, help line and pins), `PinKind`, `Group`: the one list of words shared by graphs and C# | a big table of box definitions |
| `crates/tf_logic/src/node.rs` | `LogicNode` (one box), `Value` (what flows between boxes), `ThingRef`, `Behaviour`, `Behaviours`, and each box's starting values | the data model |
| `crates/tf_logic/src/run.rs` | `Game`: Play mode with rules. Runs every chain of boxes each step, then the C# scripts; what each action box does | the interpreter |
| `crates/tf_logic/src/check.rs` | finding mistakes in a graph before playing | an analyser |
| `crates/tf_logic/src/csharp.rs` | Show as C#: a graph written as the matching C# | a code generator |
| `crates/tf_logic/src/scripts.rs` | `Scripts` (the interface for running C#), and what goes to and comes back from scripts each step | the contract between the two sides |
| `crates/tf_csharp/src/dotnet.rs` | finding the .NET 10 SDK, and saying what to install when it's missing | |
| `crates/tf_csharp/src/project.rs` | writing the scene's scripts into a project and building it with `dotnet build`, reading compiler errors | MSBuild |
| `crates/tf_csharp/src/host.rs` | `ScriptHost`: runs the built program and talks to it, one line of JSON each way per step | the bridge |
| `scripting/TerraForge.Scripting/TerraForge.cs` | what a C# script can use: `Behaviour`, `Thing`, `Position`, `[Tweak]`, `Wait` | the scripting API |
| `scripting/TerraForge.Scripting/Host.cs` | the C# side of the bridge: reads each step, calls your methods, sends back what they did | the bridge's other end |
| `apps/terraforge/src/logic_ui.rs` | Logic mode on screen: the box list, the canvas, the Inspector | the editor window |
| `apps/terraforge/src/graph_view.rs` | the canvas that draws boxes and links (shared with other graph editors) | a node-graph control |
| `apps/terraforge/src/csharp_ui.rs` | the script editor, Tweaks in the Inspector, building scripts when Play is pressed, asking before running a scene's scripts | |

## One step of rules

`Game::step` in `crates/tf_logic/src/run.rs`, 60 times a second while playing:

1. `PlayWorld::begin_step`.
2. **Gather** what came in since the last step, once, for graphs and scripts alike: physics events
   (touches, zones entered and left), keys pressed and released, and messages sent last step.
3. **Run the graphs** (`Game::run_rules`): every event box that fires (Play starts, Every step,
   Key pressed, Something enters...) starts its chain, and chains that were waiting and are due
   carry on. Each chain runs box by box until it ends or reaches a Wait. Always in the same order,
   so the same input gives the same game.
4. **Run the C# scripts** (`Game::run_scripts`), if there are any: send them the same events in
   one line of JSON, and do what they send back (move, push, show text, send a message, stop).
5. `PlayWorld::end_step`: the player moves and physics steps (see [Play mode](play.md)).

A mistake in a box or a script pauses play and names where it happened (`LogicError`). More than
`MAX_RUNS_A_STEP` box runs in one chain in one step also pauses, so a huge Repeat can't freeze
TerraForge. Each chain has its own count, so many things each running a small chain never reach it.

### Worked out once: the plan

A graph can't change while playing, so `Game::new` works out a `Plan` for each one
(`crates/tf_logic/src/plan.rs`): each box gets a number (its place in the graph's list), and its
flow links, what feeds each input pin, each pin's C# type and each variable box's variable go into
tables by that number. Running reads the tables instead of searching the graph's lists on every
pin, the way a C# compiler works out names and types once instead of on every run.

Number and bool maths goes one step further (`crates/tf_logic/src/fast.rs` and `run/fast.rs`):
the boxes feeding an `int`, `float`, `double` or `bool` pin become a small tree of plain numbers
(`N`), so `i * 2` is worked out without making, copying and dropping `Value`s. A box the tree
can't do is read the usual way inside it. `tests/fast.rs` runs hundreds of made-up graphs both
ways and checks they end the same, errors and all.

### How a chain runs

A chain is a `Task`: a little stack of "what to do next". Running a box pushes the boxes linked
to its Then pin. A Wait remembers the step to wake on and puts the task aside. This is the same
idea as a C# `async` method that `await`s, written out by hand:

```rust
// crates/tf_logic/src/run.rs (shortened)
while let Some(item) = task.stack.pop() {
    match item {
        Item::Out(out) => { /* push the boxes linked to this Then pin */ }
        Item::Run(id) => {
            let Some(node) = graph.node(id) else { continue };
            let op = node.kind.op;
            match op {
                Op::MoveBy | Op::SetPosition => {
                    let thing = self.input(graph, task, id, 1, runs)?.thing();
                    let v = Vec3::from(self.input(graph, task, id, 2, runs)?.position());
                    // ... errors for "no thing" and "the player" ...
                    let from = self.world.pose(target).map_or(Vec3::ZERO, |p| p.position);
                    let to = if op == Op::MoveBy { from + v } else { v };
                    self.world.set_position(target, to);
                    go(&mut task.stack, graph.plan, id, 0); // push the boxes on Then
                }
                // ... one case for every action box ...
            }
        }
    }
}
```

```csharp
while (task.Stack.TryPop(out var item))
{
    switch (item)
    {
        case Out o: /* push every box linked to this Then pin */ break;
        case Run r:
            if (graph.Node(r.Id) is not { } node) continue;
            switch (node.Op)
            {
                case Op.MoveBy or Op.SetPosition:
                    var thing = Input(graph, task, r.Id, 1).Thing();
                    var v = Input(graph, task, r.Id, 2).Position();
                    var from = world.Pose(target)?.Position ?? Vector3.Zero;
                    var to = node.Op == Op.MoveBy ? from + v : v;
                    world.SetPosition(target, to);
                    Go(task.Stack, plan, r.Id, 0); // push the boxes on Then
                    break;
                // ...
            }
            break;
    }
}
```

```python
while task.stack:
    item = task.stack.pop()
    match item:
        case Out(pin): ...  # push every box linked to this Then pin
        case Run(id):
            node = graph.node(id)
            if node is None:
                continue
            match node.op:
                case Op.MOVE_BY | Op.SET_POSITION:
                    thing = self.input(graph, task, id, 1).thing()
                    v = self.input(graph, task, id, 2).position()
                    p = self.world.pose(target)
                    frm = p.position if p else Vec3(0, 0, 0)
                    self.world.set_position(target, frm + v if node.op == Op.MOVE_BY else v)
                    task.stack.append(Out(id, 0))
```

Values (numbers, positions, the thing that entered) are worked out only when a box asks for them,
by following the links into its inputs (`Game::input` and `Game::value`).

## How C# scripts run

TerraForge doesn't load .NET into itself. When Play starts with C# scripts:

1. `crates/tf_csharp/src/project.rs` writes the scene's scripts, `TerraForge.cs` and `Host.cs`
   into a small project in the temporary folder and runs `dotnet build`, reusing the last build
   when nothing changed.
2. `crates/tf_csharp/src/host.rs` starts the built program and keeps it running beside TerraForge.
3. Every step, `Game::run_scripts` hands `ScriptHost::step` a `ScriptStep` (what happened); the
   host writes it as one line of JSON, `Host.cs` reads it, calls your `EveryStep`,
   `WhenSomethingEnters` and the rest, and writes back one line of commands; the host turns them
   into `ScriptCommand`s and `Game::run_scripts` carries them out.

A crash or an endless loop in a script stops that program, not TerraForge. docs/CSHARP.md has the
exact lines that go each way.

## Show as C#

`crates/tf_logic/src/csharp.rs` walks a graph from each event box and writes one line of C# per
box, using each box's C# name from `vocab.rs`, so Move becomes `MoveBy(Me, new Position(0, 1f, 0));`.
Each line remembers its box, which is how the editor shows them side by side. The test
`a_graph_shown_as_csharp_runs_the_same` in `crates/tf_csharp/tests/run.rs` plays a graph and its
C# and checks every step matches.

## To change...

| To change | Open | Change |
|---|---|---|
| what an action box does | `crates/tf_logic/src/run.rs` | its case in `Game::run_task` |
| what a value box gives | `crates/tf_logic/src/run.rs` | its case in `Game::value` |
| a box's title, help line, group or pins | `crates/tf_logic/src/vocab.rs` | its case in `Op::word` |
| a box's starting values | `crates/tf_logic/src/node.rs` | the `match op` in `LogicNode::new` |
| the order of boxes on the shelf | `crates/tf_logic/src/vocab.rs` | the order of `enum Op` and of the `ALL` list under it |
| how long Show text stays up | `crates/tf_logic/src/run.rs` | `TEXT_SECONDS` |
| the most box runs in a step | `crates/tf_logic/src/run.rs` | `MAX_RUNS_A_STEP` |
| a mistake's message | search for the words in `crates/tf_logic/src/run.rs` | |
| what a C# script can call | `scripting/TerraForge.Scripting/TerraForge.cs` | the methods on `Behaviour` |
| how long a script step may run before it's stopped | `crates/tf_csharp/src/host.rs` | `step_timeout` (2 seconds) where `ScriptHost` is made |
| where scripts are built, which .NET is needed | `crates/tf_csharp/src/project.rs`, `crates/tf_csharp/src/dotnet.rs` | |

### Add a new box

Say you want a **Set gravity** box. A box touches five places, and the compiler walks you through
most of them: adding the case to `Op` makes every `match` on `Op` that doesn't handle it stop
building, with an error that names the file and line.

1. `crates/tf_logic/src/vocab.rs`: add `SetGravity` to `enum Op` where it belongs on the shelf,
   add it to `Op::ALL` (and raise the number in `[Op; 43]`), and add its `Word` in `Op::word`:
   title, C# name (`"SetGravity"`), group (`G::Actions`), one help line, its pins (`GO` and a
   Number pin), and `THEN`.
2. `crates/tf_logic/src/node.rs`: give its Number pin a starting value in `LogicNode::new`, if 0
   isn't right.
3. `crates/tf_logic/src/run.rs`: add its case in `Game::run_task`: read the input with
   `self.input(...)`, do the thing (here, through a new method on `PlayWorld` in
   `crates/tf_play/src/world.rs`), then `task.stack.push(then(0))`.
4. `crates/tf_logic/src/csharp.rs`: add its case, writing `SetGravity(9.81f);`.
5. `scripting/TerraForge.Scripting/TerraForge.cs`: add `public void SetGravity(float g)` to
   `Behaviour`, so Show as C# runs. For it to reach TerraForge it needs a command:
   `Host.cs` writes it, `crates/tf_csharp/src/host.rs` reads it into a new `ScriptCommand` case in
   `crates/tf_logic/src/scripts.rs`, and `Game::run_scripts` carries it out.

Then add a test in `crates/tf_logic/tests/run.rs` that builds a small graph with the box and checks
what it does, and add the box to docs/LOGIC.md's table of boxes. The box shows on the shelf in
Logic mode by itself, because `apps/terraforge/src/logic_ui.rs` lists `Op::ALL` by group. The
test `every_word_has_a_title_csharp_name_and_help` checks that every box in `Op::ALL` has a title,
a C# name, a help line ending in a full stop and a starting value for each input, and that no two
boxes share a title.

Every box also needs a line in `crates/tf_logic/src/vocab/uses.rs` saying where to use it (the
compiler asks for it, as that `match` lists every box), and a case in `csharp.rs` so its hover
note can show its C# line; `crates/tf_logic/tests/types.rs` checks both.

### Types, fields and local variables

`crates/tf_logic/src/types.rs` works out what the C# compiler would: which variable a Variable or
Set variable box means (a field in `Behaviour::fields`, or a local made by a Local variable box
in scope), and what type a box with `PinKind::Same` pins works in (`int` + `float` is `float`).
It walks each chain as a C# method, with a list of blocks like C#'s braces, so a local only
reaches the boxes after it in its block. `check.rs` turns its findings and C#'s conversion rules
(`PinKind::fits`) into Things to fix. `crates/tf_logic/src/run/arith.rs` does the maths in each
type with C#'s answers, and `names.rs` holds what makes a C# name. In C# terms: `Typing` is the
compiler's symbol table, `VarRef` is a resolved name, and `Value::fit` and `Value::cast` are
C#'s implicit and explicit conversions.

To add a type: a `PinKind` and a `Value` case (`vocab.rs`, `node.rs`), its `cast` and `fits`
rules, its C# literal in `csharp.rs`, a pin colour and a value editor in
`apps/terraforge/src/logic_ui.rs`.

### Lists, arrays and loops

`crates/tf_logic/src/items.rs` holds a list's items behind an `Arc<Mutex<...>>`, so cloning a
`Value::List` shares the list, as copying a C# reference does; `Value::fresh` makes a separate copy
(each thing's starting list). A version number goes up with every change, which is how For each
spots a list changed under it, as .NET's `List<T>` does. In the task stack, a loop pushes its turns
and then an `Item::LoopEnd`: Break pops down to that, Continue pops down to the next turn's marker
(`Index`, `WhileCheck` or `Each`). `PinKind::List(Elem)` and `Array(Elem)` are the types, and
`PinKind::Item` is a pin that takes the element type of the list linked in (`types::item_of`).

### Unity's library

`crates/tf_logic/src/run/library.rs` works out Mathf, Vector2, Color, Lerp, Move towards and the
string methods the way Unity and .NET do (Unity's `Mathf.Round` is .NET's `Math.Round`, which takes
a half to the even number, so this uses `round_ties_even`). `crates/tf_logic/src/fill.rs` reads a
Text with values template as C#'s `$"..."` reads it, and `types.rs` finds each `{name}` in scope
(`Typing::fills`). The C# side is in `scripting/TerraForge.Scripting/TerraForge.cs`: `Mathf`,
`Vector2`, `Color` and `Debug` there are copies of Unity's, so a graph shown as C# runs the same.

### Your own methods, enums and structs

`crates/tf_logic/src/defs.rs` holds `MethodDef`, `EnumDef` and `StructDef` (on `Behaviour`) and
`Behaviour::sync_boxes`, which gives each Method, Call, Return, Enum value, new, Fields of, Set
field and Switch box the pins, names and cases its definition has now: call it after changing a
definition or a link. A box's pins come from `LogicNode::inputs()` and `outputs()`, which add the
box's own `pins` (and Result, Value and the Switch cases) to the word's fixed pins. Your own types
are `PinKind::Enum(u8)` and `PinKind::Struct(u8)`, numbered by their place in the behaviour's
lists; `Behaviour::type_name` gives their C# names and `Behaviour::remove_type` takes one out and
moves the later numbers up. `Value::Enum` and `Value::Struct` carry a `Label` (their name, for
text) that never counts when values are compared. In `run.rs` a Call pushes a `Frame` (the
caller's locals and event values), runs the method's chain, and an `Item::CallEnd` puts the frame
back and keeps the result; Return pops down to it. More than 200 frames deep stops play with
`StackOverflowException`. `types.rs` checks every path of a method that gives something back ends
in a Return (`def_issues` checks the definitions' names). The game keeps its behaviours in an
`Arc`, so a step can read their types while it runs the rules.

### Give C# scripts something new to read

Things a script reads (like `Position`) come in with each step. `ScriptStep` in
`crates/tf_logic/src/scripts.rs` is what's sent; `ScriptHost::step` in `crates/tf_csharp/src/host.rs`
writes it as JSON; `Host.cs` reads it into its own fields; `TerraForge.cs` offers it to scripts.
Add the value in all four, in that order.

## Tests that cover it

`crates/tf_logic/tests/run.rs`: hello when play starts; a door opens when the player walks into
its zone; Wait carries on after the right number of steps; Repeat and Change variable count up; a
Repeat over the limit pauses play and names the box; timers, keys and values; the same rules give
the same game; C# behaviours run beside the graphs (with a pretend script host); every word has a
title, a C# name and help. `crates/tf_logic/tests/csharp.rs`: the door as C#, values, Ifs and
Repeats. `crates/tf_logic/tests/types.rs`: locals and their blocks, Repeat's `i`, C# division,
casts, text, constants, an old scene carrying over, and a note and C# line for every box. `crates/tf_csharp/tests/run.rs` builds and runs real C# (skipped without the .NET 10
SDK): a graph shown as C# runs the same, tweaks, mistakes naming the file and line, a loop that
never ends is stopped, printing, typed fields and locals giving the same answers, and a list
with For each giving the same answer. `crates/tf_logic/tests/lists.rs`: list and array boxes,
For each, While, Break, Continue, C#'s exceptions, shared lists and `else if`.
`crates/tf_logic/tests/library.rs`: Mathf, Vector2, Color, vectors, string methods, Text with
values, Sort, Reverse and Write to the log.
`crates/tf_logic/tests/methods.rs`: methods with parameters and a result, a method calling itself,
too many calls, a path with no Return, Switch on an enum and on an int, Break in a Switch, structs
made, read, set and copied, a struct holding itself, taking out an unused enum, and saving.
`crates/tf_csharp/tests/run.rs` also runs a method, an enum, a Switch and a struct as real C#.

Source of truth: `crates/tf_logic`, `crates/tf_csharp`, `scripting/TerraForge.Scripting`,
`apps/terraforge/src/logic_ui.rs`, `apps/terraforge/src/logic_ui/defs.rs` and `apps/terraforge/src/csharp_ui.rs`. Change this page with them.
