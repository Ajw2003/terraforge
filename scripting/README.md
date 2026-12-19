# TerraForge scripting (C#)

`TerraForge.Scripting/` holds the two files every C# script project is built with:

- `TerraForge.cs`: what a behaviour can use (`Behaviour`, `Thing`, `Position`, `[Tweak]`,
  `[Action]`), with the same words as the Logic graph's boxes.
- `Host.cs`: the small program that runs the behaviours in Play mode and talks to TerraForge
  one line of JSON per step.

TerraForge copies both into a project with the scene's scripts and builds it with the .NET 10
SDK (`crates/tf_csharp`). The scripts run in their own program, so a broken script can't take
TerraForge down. docs/CSHARP.md has the details. MIT licence.
