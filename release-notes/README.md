# Release notes

What changed in each version of TerraForge, written for the people who use
it. TerraForge shows these in Help > What's new, with no internet needed,
and the Release workflow puts the same words on each GitHub release.

`CHANGELOG.md` at the top of the repository is the builders' log, with file
names and details. This folder is the short, friendly version.

## Add your line (every pull request that changes what people see)

Add one small file to `next/`, named after your branch, for example
`next/player-controller.md`. Each line is one change, starting with what
kind it is:

```
- New: Third-person play as the scene's character, with a camera that follows behind.
- Better: Walking up slopes and stairs feels smoother.
- Fixed: Jumping from a moving platform no longer drops you through it.
- Good to know: The Walker settings moved to the Play section of the Inspector.
```

- Write for someone using TerraForge, not for someone reading the code: what
  they can do now, in plain words, with the names they see on screen.
  No file names.
- One file per pull request, so two pull requests never touch the same file.
- A pull request that changes nothing people see (tests, docs for builders,
  CI) needs no file.
- Lines may wrap: a line that starts with spaces carries on the one above.

## Make the notes for a new version

When you change the version in `Cargo.toml` (README, "Make a new release"),
gather the lines in `next/` into that version's file:

```
cargo release-notes 0.8.0 "One sentence that says what this version is about."
```

It writes `0.8.0.md` with today's date, sorts the lines into New, Better,
Fixed and Good to know, and empties `next/`. Read it through and tidy the
words before you merge. The checks fail if the version in `Cargo.toml` has no
notes file, so a release can't go out without them.

## The version file

```
# TerraForge 0.8.0

Released 20 December 2026

One sentence that says what this version is about.

## New

- ...
```

The sections are `New`, `Better`, `Fixed` and `Good to know`, in that order,
and each one is left out when it has nothing in it.
