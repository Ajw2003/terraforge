# Saved crashes

Each `.txt` file here is a list of steps that once crashed TerraForge or
broke one of the app tester's checks, as the tester printed it. The
`monkey::tests::repros` test replays every file on each `cargo test`, so a
crash that was fixed stays fixed. See docs/TESTING.md.
