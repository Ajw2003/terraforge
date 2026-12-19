# Rust for C# and Python people

Rust looks strange for a day and familiar after a week. Most of it maps straight onto things you
already know from C# or Python; a few ideas are new, and this page spends its time on those.
Every Rust example is from TerraForge, shortened, with the file it came from.

On this page:

1. [Reading a file](#1-reading-a-file)
2. [Values and types](#2-values-and-types)
3. [Structs and methods: classes](#3-structs-and-methods-classes)
4. [Enums: the part C# doesn't quite have](#4-enums-the-part-c-doesnt-quite-have)
5. [match: switch that can't forget a case](#5-match-switch-that-cant-forget-a-case)
6. [Option: null, made visible](#6-option-null-made-visible)
7. [Result and ?: errors without exceptions](#7-result-and--errors-without-exceptions)
8. [Ownership and borrowing: the one new idea](#8-ownership-and-borrowing-the-one-new-idea)
9. [Collections](#9-collections)
10. [Iterators and closures: LINQ and comprehensions](#10-iterators-and-closures-linq-and-comprehensions)
11. [Traits: interfaces](#11-traits-interfaces)
12. [derive and serde: attributes that write code](#12-derive-and-serde-attributes-that-write-code)
13. [Modules and pub: namespaces and access](#13-modules-and-pub-namespaces-and-access)
14. [Macros: the names ending in !](#14-macros-the-names-ending-in-)
15. [Tests](#15-tests)
16. [Panics: the crash](#16-panics-the-crash)
17. [Lifetimes: the 'a you sometimes see](#17-lifetimes-the-a-you-sometimes-see)
18. [Compiler messages and what they mean](#18-compiler-messages-and-what-they-mean)

## 1 Reading a file

```rust
//! Fixed steps from frames of any length.        <- the file's note (like a summary on the file)

use tf_physics::STEP;                              <- using / import

/// Play speeds people can pick.                   <- a doc comment for the next item (/// summary)
pub const SPEEDS: [f32; 3] = [1.0, 0.5, 0.25];     <- public constant
```

From `crates/tf_play/src/clock.rs`. Comments: `//` is an ordinary comment, `///` documents the
item below it (C#'s `/// <summary>`, Python's docstring), and `//!` documents the whole file or
crate. rust-analyzer shows `///` notes when you hover a name.

Two things trip up everyone at first:

- **The last line of a block, without a `;`, is its value.** `fn between(&self) -> f32 { (self.owed
  / STEP).clamp(0.0, 1.0) }` returns that number: no `return` needed. With a `;` it would return
  nothing. `return` exists for leaving early.
- **`if` and `match` give values too**, like C#'s `? :` and switch expressions:
  `let speed = if a.run { 3.0 } else { 1.0 };` (`crates/tf_play/src/player.rs`).

## 2 Values and types

| Rust | C# | Python | Notes |
|---|---|---|---|
| `let x = 5.0;` | `var x = 5.0f;` | `x = 5.0` | Can't be changed after. |
| `let mut x = 5.0;` | `var x = 5.0f;` | `x = 5.0` | `mut` lets it change. Everything is read-only unless it says `mut`. |
| `f32`, `f64` | `float`, `double` | `float` | TerraForge uses `f32` almost everywhere. |
| `i32`, `u32`, `u64` | `int`, `uint`, `ulong` | `int` | `u` means no minus numbers. |
| `usize` | `int` used as an index | `int` | The type for lengths and indexes. |
| `bool` | `bool` | `bool` | |
| `String` | `string` (one you own) | `str` | Text that can grow. |
| `&str` | a string you were handed | `str` | Borrowed text, often a literal like `"Stays still"`. |
| `[f32; 3]` | `float[3]`, fixed size | a 3-tuple | |
| `(u64, Vec3)` | `(ulong, Vector3)` | `tuple` | Tuples work as in C#. |
| `Vec3` | `System.Numerics.Vector3` | a numpy 3-vector | From the `glam` maths library. |
| `x as f32` | `(float)x` | `float(x)` | Casts are always written out. |

Rust never converts numbers by itself: `width - 1` where `width` is a `usize`, times a spacing
that is an `f32`, has to be written `(width - 1) as f32 * spacing` (`crates/tf_physics/src/world.rs`).
A float needs its dot: `1.0`, not `1`.

A name can be declared again with `let`, which makes a new variable that hides the old one
("shadowing"). `let wish = wish.clamp_length_max(1.0) * s.speed;` in the walker takes the wanted
direction and replaces it with the wanted speed. C# doesn't allow this; Python does it all the time.

## 3 Structs and methods: classes

A `struct` holds the fields; a separate `impl` block holds the methods. Together they are a class.

```rust
// crates/tf_play/src/clock.rs (shortened)
pub struct Clock {
    pub paused: bool,
    pub speed: f32,
    owed: f32,            // no `pub`: private
    pub steps: u64,
}

impl Clock {
    /// How many steps this frame needs, and whether some were dropped.
    pub fn advance(&mut self, frame_seconds: f32) -> (u32, bool) {
        if self.paused {
            return (0, false);
        }
        self.owed += frame_seconds.max(0.0) * self.speed.max(0.0);
        let mut steps = 0;
        while self.owed >= STEP && steps < MAX_STEPS_A_FRAME {
            self.owed -= STEP;
            steps += 1;
        }
        let dropped = self.owed >= STEP;
        if dropped {
            self.owed %= STEP;
        }
        (steps, dropped)
    }
}
```

```csharp
public class Clock
{
    public bool Paused;
    public float Speed = 1f;
    float owed;
    public ulong Steps;

    public (uint steps, bool dropped) Advance(float frameSeconds)
    {
        if (Paused) return (0, false);
        owed += MathF.Max(frameSeconds, 0f) * MathF.Max(Speed, 0f);
        uint steps = 0;
        while (owed >= Step && steps < MaxStepsAFrame) { owed -= Step; steps++; }
        bool dropped = owed >= Step;
        if (dropped) owed %= Step;
        return (steps, dropped);
    }
}
```

```python
class Clock:
    def __init__(self):
        self.paused = False
        self.speed = 1.0
        self._owed = 0.0
        self.steps = 0

    def advance(self, frame_seconds: float) -> tuple[int, bool]:
        if self.paused:
            return 0, False
        self._owed += max(frame_seconds, 0.0) * max(self.speed, 0.0)
        steps = 0
        while self._owed >= STEP and steps < MAX_STEPS_A_FRAME:
            self._owed -= STEP
            steps += 1
        dropped = self._owed >= STEP
        if dropped:
            self._owed %= STEP
        return steps, dropped
```

The first word in the brackets says what the method may do with the object:

| Rust | Means | C# | Python |
|---|---|---|---|
| `fn f(&self)` | reads the object | an ordinary method | `def f(self)` |
| `fn f(&mut self)` | changes the object | an ordinary method | `def f(self)` |
| `fn f(self)` | uses the object up (it's gone afterwards) | rare; like `Dispose` | |
| `fn f()` (no self) | doesn't need an object | `static` | `@staticmethod` |

`Self` means "this type", so `Self::default()` in `impl Clock` is `Clock::default()`.

There are no constructors. A function that makes one, usually called `new`, is a static method
that returns `Self`: `PlayWorld::new(&scene, kind, settings)` is `new PlayWorld(scene, kind,
settings)`. Calling a method on a value is the same as in C#: `clock.advance(dt)`.

### Default and "the same, but"

`impl Default for Clock { fn default() -> Self { ... } }` is the parameterless constructor, and
`Clock::default()` calls it. A struct can be built from another with a few fields changed:

```rust
// crates/tf_physics/src/settings.rs
Self {
    solid: is_tree,
    shape: if is_tree { Shape::Capsule } else { Shape::Automatic },
    ..Self::default()          // every other field from the default
}
```

That is C#'s `Settings.Default with { Solid = isTree, Shape = ... }` on a record, or Python's
`dataclasses.replace(Settings(), solid=is_tree, shape=...)`.

## 4 Enums: the part C# doesn't quite have

A plain enum is a C# enum:

```rust
// crates/tf_physics/src/settings.rs
pub enum Moves {
    StaysStill,
    PushedByPhysics,
    MovedByLogic,
}
```

But a Rust enum's cases can each carry their own data. This is the biggest thing Rust has that C#
doesn't have built in:

```rust
// crates/tf_play/src/world.rs
pub enum Problem {
    LeftOut { id: u64, name: String },
    FellOut { id: u64, name: String },
    StartMoved,
}
```

In C# you would write an abstract base with one small class per case:

```csharp
public abstract record Problem
{
    public sealed record LeftOut(ulong Id, string Name) : Problem;
    public sealed record FellOut(ulong Id, string Name) : Problem;
    public sealed record StartMoved : Problem;
}
```

```python
@dataclass
class LeftOut:  id: int; name: str
@dataclass
class FellOut:  id: int; name: str
@dataclass
class StartMoved: pass
Problem = LeftOut | FellOut | StartMoved
```

A value is always exactly one of the cases, with that case's data and nothing else. Logic boxes'
values (`Value` in `crates/tf_logic/src/node.rs`: a number, a yes/no, text, a position or a thing)
and physics events (`Event` in `crates/tf_physics/src/world.rs`) are built the same way.

## 5 match: switch that can't forget a case

`match` is C#'s switch expression with patterns, or Python's `match`. The compiler checks that
every case is handled: add a new kind of `Problem` and every `match` on it stops building until
it says what to do with the new kind. That is how TerraForge makes sure a new Logic box can't be
half-added (see [Logic](logic.md#add-a-new-box)).

```rust
// crates/tf_play/src/world.rs
pub fn message(&self) -> String {
    match self {
        Self::LeftOut { name, .. } => format!("{name} has no shape physics can use, so it is left out."),
        Self::FellOut { name, .. } => format!("{name} fell out of the world and was stopped."),
        Self::StartMoved => "The view was off the ground, so you start in the middle of it.".into(),
    }
}
```

```csharp
public string Message() => this switch
{
    LeftOut { Name: var name } => $"{name} has no shape physics can use, so it is left out.",
    FellOut { Name: var name } => $"{name} fell out of the world and was stopped.",
    StartMoved => "The view was off the ground, so you start in the middle of it.",
};
```

```python
def message(p: Problem) -> str:
    match p:
        case LeftOut(name=name): return f"{name} has no shape physics can use, so it is left out."
        case FellOut(name=name): return f"{name} fell out of the world and was stopped."
        case StartMoved():       return "The view was off the ground, so you start in the middle of it."
```

Pattern pieces you'll see: `..` means "the other fields, which I don't need"; `_` matches
anything; `A | B` matches either; `Some(x) if x > 3` adds a condition (C#'s `when`).

`if let` is a match with one case: `if let Some(p) = self.physics.pose(id) { t.now = p; }` means
"if there is a pose, use it". `let Some(x) = ... else { return ... };` means "get the value or
leave now", and `while let` loops while the pattern matches.

## 6 Option: null, made visible

Rust has no null. A value that might be missing has the type `Option<T>`: either `Some(value)`
or `None`. It is C#'s `T?` with nullable checks turned on, except the compiler won't let you use
the value until you've handled `None`.

```rust
// crates/tf_play/src/world.rs
pub fn pose(&self, id: u64) -> Option<Pose> {
    self.find(id).map(|m| m.now)
}
```

```csharp
public Pose? Pose(ulong id) => Find(id)?.Now;
```

```python
def pose(self, id: int) -> Pose | None:
    m = self.find(id)
    return m.now if m is not None else None
```

The common helpers:

| Rust | C# | Python |
|---|---|---|
| `x.map(\|v\| v.position)` | `x?.Position` | `x.position if x else None` |
| `x.unwrap_or(d)` | `x ?? d` | `x if x is not None else d` |
| `x.map_or(d, \|v\| f(v))` | `x is { } v ? F(v) : d` | |
| `x.is_some()`, `x.is_none()` | `x != null`, `x == null` | `x is not None` |
| `x?` inside a function that returns Option | `if (x == null) return null;` | |
| `x.unwrap()` | `x!.Value` (and crash if null) | `assert x is not None` |

## 7 Result and ?: errors without exceptions

There are no exceptions. A function that can fail returns `Result<T, E>`: either `Ok(value)` or
`Err(error)`. The error is an ordinary value, often an enum saying why.

```rust
// crates/tf_physics/src/world.rs (shortened)
pub enum AddError { NotActive, BadShape, AlreadyThere }

pub fn add(&mut self, id: ThingId, settings: &Settings, shape: &Resolved, pose: Pose, scale: f32)
    -> Result<(), AddError>
{
    if !settings.is_active() {
        return Err(AddError::NotActive);
    }
    if self.things.contains_key(&id) {
        return Err(AddError::AlreadyThere);
    }
    let (offset, shared) = shape.shared(scale).ok_or(AddError::BadShape)?;
    // ... build the body ...
    Ok(())
}
```

`()` is "nothing", like `void`, so `Result<(), AddError>` is "worked, or failed for this reason".
`?` at the end of a line means "if this failed, return the failure from this function now;
otherwise carry on with the value". It is the try-and-rethrow you'd write in C#, in one letter.

```csharp
public enum AddError { NotActive, BadShape, AlreadyThere }

// The closest C#: return the error instead of throwing.
public AddError? Add(ThingId id, Settings settings, Resolved shape, Pose pose, float scale)
{
    if (!settings.IsActive) return AddError.NotActive;
    if (things.ContainsKey(id)) return AddError.AlreadyThere;
    var parts = shape.Shared(scale);      // null when no shape can be built
    if (parts is null) return AddError.BadShape;
    // ... build the body ...
    return null;
}
```

```python
class AddError(Enum): NOT_ACTIVE = 1; BAD_SHAPE = 2; ALREADY_THERE = 3

def add(self, id, settings, shape, pose, scale):
    # AddFailed: an exception class of your own that carries the reason
    if not settings.is_active(): raise AddFailed(AddError.NOT_ACTIVE)
    ...
```

The caller decides what a failure means. `PlayWorld::new` in `crates/tf_play/src/world.rs` turns
`BadShape` into a "left out" message and carries on, so one broken model never stops play:

```rust
let in_physics = match add(&mut physics, t) {
    Ok(()) => true,
    Err(AddError::NotActive | AddError::AlreadyThere) => false,
    Err(AddError::BadShape) => {
        problems.push(Problem::LeftOut { id: t.id, name: t.name.clone() });
        false
    }
};
```

## 8 Ownership and borrowing: the one new idea

In C# and Python, many variables can point at one object, and the garbage collector frees it when
nobody points at it. Rust has no garbage collector. Instead, the compiler follows three rules, and
memory is freed the moment its owner goes away:

1. **Every value has one owner.** `let a = String::from("door"); let b = a;` moves the text into
   `b`. Using `a` afterwards is a compile error ("borrow of moved value"). Passing a value into a
   function moves it in too.
2. **You can lend it out.** `&a` lends it to read; `&mut a` lends it to change. Lending doesn't
   move it, and when the borrow ends you have it back. Function arguments are usually borrows:
   `fn add(&mut self, settings: &Settings, ...)` reads `settings` and changes `self`.
3. **Many readers, or one writer, never both at once.** While anything holds `&mut a`, nothing
   else may look at `a`. This is what makes Rust code free of a whole family of bugs (a list
   changed while it's being walked through, two threads writing one value).

Small values that are cheap to copy, like numbers, `Vec3` and `Pose`, are marked `Copy`, and
behave like C# structs: assigning copies them, and none of the above matters. For the rest,
`.clone()` makes a real copy when you need one, like a deep copy in C#.

What this looks like in practice: when the compiler complains, you are usually trying to change
something while you're also reading it. TerraForge has a good example in
`crates/tf_logic/src/run.rs`. Running the rules reads the graphs in `self.behaviours` while the
running changes `self` (it moves things, starts timers). Rust won't lend `self` to change while
part of it is lent to read, so the code takes the graphs out, runs, and puts them back:

```rust
let behaviours = std::mem::take(&mut self.behaviours);   // take them out, leaving an empty list
let mut result = self.run_rules(&behaviours, now, &inputs); // read them while changing self
self.behaviours = behaviours;                              // put them back
```

The three usual fixes, in the order to try them:

1. **Make the borrow shorter**: read what you need into a local variable first, then change.
2. **Take it out and put it back**, as above (`std::mem::take`, or `Option::take`).
3. **Clone it**, when it's small or rare. Not wrong, just slower if it's big and every frame.

Where you'll see `&` and `&mut` in signatures, read them as "reads" and "changes". `&[f32]` is a
borrowed slice of a list (C#'s `ReadOnlySpan<float>`); `&mut [f32]` is `Span<float>`.

## 9 Collections

| Rust | C# | Python | TerraForge uses it for |
|---|---|---|---|
| `Vec<T>` | `List<T>` | `list` | almost every list |
| `HashMap<K, V>` | `Dictionary<K, V>` | `dict` | lookups where order doesn't matter |
| `BTreeMap<K, V>` | `SortedDictionary<K, V>` | `dict` kept sorted | things in physics, variables, timers |
| `BTreeSet<T>` | `SortedSet<T>` | `set` kept sorted | things touched while playing |
| `[T; N]` | `T[]` of a fixed length | `tuple` | positions as `[f32; 3]` |
| `&[T]` | `ReadOnlySpan<T>` | a view of a list | heights handed to the ground |

TerraForge picks the sorted kinds (`BTree...`) in Play mode on purpose: walking through them
always goes in the same order, so the same input always gives the same game.

## 10 Iterators and closures: LINQ and comprehensions

`.iter()` starts a chain, the steps are lazy as in LINQ, and `.collect()` turns the result into a
list (like `.ToList()`). A closure is `|arguments| body`, C#'s `arguments => body`.

```rust
// crates/tf_play/src/world.rs
pub fn things_with_key<'a>(&'a self, key: &'a str) -> impl Iterator<Item = u64> + 'a {
    self.things
        .iter()
        .filter(move |t| t.key == key)
        .map(|t| t.id)
}
```

```csharp
public IEnumerable<ulong> ThingsWithKey(string key) =>
    things.Where(t => t.Key == key).Select(t => t.Id);
```

```python
def things_with_key(self, key: str):
    return (t.id for t in self.things if t.key == key)
```

`impl Iterator<Item = u64>` is "some lazy sequence of u64", like `IEnumerable<ulong>`. `move` in
front of a closure makes it keep its own copy of what it uses (here `key`), for closures that
outlive the line they're on.

| Rust | C# LINQ | Python |
|---|---|---|
| `.map(f)` | `.Select(f)` | `(f(x) for x in xs)` |
| `.filter(f)` | `.Where(f)` | `(x for x in xs if f(x))` |
| `.find(f)` | `.FirstOrDefault(f)` (gives `Option`) | `next((x for x in xs if f(x)), None)` |
| `.any(f)`, `.all(f)` | `.Any(f)`, `.All(f)` | `any(...)`, `all(...)` |
| `.count()` | `.Count()` | `sum(1 for _ in xs)` |
| `.enumerate()` | `.Select((x, i) => ...)` | `enumerate(xs)` |
| `.rev()` | `.Reverse()` | `reversed(xs)` |
| `.collect::<Vec<_>>()` | `.ToList()` | `list(...)` |
| `for t in &self.things` | `foreach (var t in things)` | `for t in self.things:` |
| `for t in &mut self.things` | `foreach`, changing each item | |
| `for i in 0..steps` | `for (int i = 0; i < steps; i++)` | `for i in range(steps):` |

## 11 Traits: interfaces

A trait is an interface. `impl Trait for Type` is `class Type : ITrait`.

```rust
// crates/tf_logic/src/scripts.rs
pub trait Scripts {
    fn start(&mut self, start: &ScriptStart) -> Result<(), ScriptError>;
    fn step(&mut self, step: &ScriptStep) -> Result<Vec<ScriptCommand>, ScriptError>;
    /// Lines the scripts printed since the last call, oldest first.
    fn take_printed(&mut self) -> Vec<String> {
        Vec::new()
    }
}
```

```csharp
public interface IScripts
{
    void Start(ScriptStart start);                       // throws ScriptError
    List<ScriptCommand> Step(ScriptStep step);           // throws ScriptError
    List<string> TakePrinted() => new List<string>();    // a default interface method
}
```

```python
class Scripts(Protocol):
    def start(self, start: ScriptStart) -> None: ...
    def step(self, step: ScriptStep) -> list[ScriptCommand]: ...
    def take_printed(self) -> list[str]: return []
```

`crates/tf_csharp/src/host.rs` has `impl Scripts for ScriptHost`, the real one that talks to
.NET, and the tests in `crates/tf_logic/tests/run.rs` can hand the game a pretend one. A field that
holds "anything that is Scripts" is written `Option<Box<dyn Scripts>>` (`crates/tf_logic/src/run.rs`):
`Box<dyn Scripts>` is "an object of some class that implements IScripts", and the `Option` lets
it be missing, so read the whole thing as `IScripts? scripts`.

Generics work as in C#: `Graph<LogicNode>` is a graph of Logic boxes, and `fn f<T: Scripts>(x: T)`
is `void F<T>(T x) where T : IScripts`.

## 12 derive and serde: attributes that write code

```rust
// crates/tf_physics/src/walker.rs
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct WalkerSettings { /* ... */ }
```

`#[...]` is an attribute, like C#'s `[...]`. `derive` asks the compiler to write the code for you:

| derive | Gives you | C# | Python |
|---|---|---|---|
| `Debug` | printing for debugging (`{:?}`) | a generated `ToString()` | `__repr__` |
| `Clone` | `.clone()`, a full copy | a copy constructor | `copy.deepcopy` |
| `Copy` | copies on assignment, like a struct | `struct` | |
| `PartialEq` | `==` | a generated `Equals` (records do this) | `__eq__` (dataclasses do this) |
| `Default` | `T::default()` from each field's default | parameterless constructor | |
| `Serialize`, `Deserialize` | reading and writing JSON and other formats | `System.Text.Json` | `json` with dataclasses |

`#[serde(default)]` means "a field missing from the file gets its default value", so older scene
files keep opening after a new setting is added (tested in `crates/tf_physics/tests/settings_file.rs`).

## 13 Modules and pub: namespaces and access

- A crate is a project; `mod clock;` in `lib.rs` pulls in `clock.rs`, like a file in a namespace.
- `use tf_physics::STEP;` is `using`. `crate::` means "from the root of this crate", `super::`
  means "from the module above".
- `pub use world::{FALL_LIMIT, Frame, PlayWorld, Problem};` in `lib.rs` re-exports them, so other
  crates write `tf_play::PlayWorld`, not `tf_play::world::PlayWorld`. A crate's `lib.rs` is the
  list of everything it offers.

| Rust | C# |
|---|---|
| (nothing) | `private` (to the module, which is roughly the file) |
| `pub(crate)` | `internal` |
| `pub` | `public` |

## 14 Macros: the names ending in !

A name with `!` is a macro: code that writes code when it builds. The ones you'll meet:

| Rust | C# | Python |
|---|---|---|
| `format!("{name} fell out")` | `$"{name} fell out"` | `f"{name} fell out"` |
| `println!(...)`, `eprintln!(...)` | `Console.WriteLine`, `Console.Error.WriteLine` | `print(...)`, `print(..., file=sys.stderr)` |
| `dbg!(x)` | `Debug.WriteLine(x)`, plus the file and line; it gives `x` back, so it fits inside a line | `print(f"{x=}")` |
| `vec![1, 2, 3]` | `new List<int> { 1, 2, 3 }` | `[1, 2, 3]` |
| `assert!(x)`, `assert_eq!(a, b)` | `Assert.True(x)`, `Assert.Equal(a, b)` | `assert x`, `assert a == b` |
| `panic!("why")` | `throw new Exception("why")` that nobody catches | `raise` that nobody catches |

Inside `format!`, `{}` shows a value for people, `{:?}` shows it for debugging, and `{:.1}` gives
one decimal place.

## 15 Tests

```rust
// crates/tf_physics/src/settings.rs
#[cfg(test)]                      // this module only exists when testing
mod tests {
    use super::*;                 // everything from the file above

    #[test]
    fn exact_falls_back_to_automatic_when_it_moves() {
        let mut s = Settings { shape: Shape::Exact, ..Settings::default() };
        assert_eq!(s.effective_shape(), Shape::Exact);
        s.moves = Moves::PushedByPhysics;
        assert_eq!(s.effective_shape(), Shape::Automatic);
    }
}
```

`#[test]` is xUnit's `[Fact]` or a pytest `test_` function. Tests inside a file can see its
private parts; tests in a crate's `tests/` folder see only what's `pub`, like a separate test
project. Test names are whole sentences in TerraForge, so a failure reads as what went wrong.

## 16 Panics: the crash

A **panic** is an exception nobody catches: the program stops and prints where. `.unwrap()` on a
`None` or an `Err`, an index past the end of a list, and dividing a whole number by zero all panic.
TerraForge avoids panics anywhere a person's work could be lost: Play mode turns mistakes into
messages, and broken C# scripts run in a program of their own. When a panic does happen,
[Debugging](DEBUGGING.md#when-it-crashes) shows how to find the line.

## 17 Lifetimes: the 'a you sometimes see

`fn things_with_key<'a>(&'a self, key: &'a str) -> impl Iterator<Item = u64> + 'a` has `'a`
three times. It's a note to the compiler: "the sequence this gives back reads from `self` and
`key`, so it can't be kept after either of them is gone". You read it as that and move on; you
rarely have to write one, and the compiler says when you do.

## 18 Compiler messages and what they mean

The compiler's messages are long but kind: they show the line, explain the problem and often give
the fix. In VS Code, hover the red line, or open the **Problems** panel. A few you will meet:

| Message | In plain words | Usual fix |
|---|---|---|
| `borrow of moved value: x` | You gave `x` away earlier, then used it. | Lend it with `&x`, or `.clone()` it before giving it away. |
| `cannot borrow x as mutable because it is also borrowed as immutable` | You're changing something while also reading it. | See [section 8](#8-ownership-and-borrowing-the-one-new-idea). |
| `cannot assign twice to immutable variable` | The variable isn't `mut`. | Add `mut` to its `let`. |
| `mismatched types: expected f32, found f64` (or `usize`) | Numbers don't convert themselves. | Add `as f32`, or write `1.0_f32`. |
| `non-exhaustive patterns: X not covered` | A `match` doesn't handle a case, often one you just added. | Add the missing case. This is the compiler showing you everywhere a new case needs handling. |
| `the trait bound X: Y is not satisfied` | The type doesn't implement an interface the code needs. | Add a `#[derive(...)]` or an `impl Y for X`. |
| `unused variable` (a warning) | Not an error, but the checks on GitHub treat warnings as errors. | Use it, remove it, or start its name with `_`. |
| `explain: rustc --explain E0502` | Every error has a number with a long explanation. | Run that command, or search the number. |

**Clippy** is a second checker with style and correctness hints ("this could be simpler").
GitHub runs it on every pull request, and its messages also say how to fix them.
