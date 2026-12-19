# Design: motion control and multiplayer
Date: 2026-12-19. Mode: standard. Size: full. Status: approved by the owner on 2026-12-19. Nothing is built.

Builds on: `2026-12-19-play-mode-design.md` (Play mode, input actions, players) and `2026-12-19-logic-graph-design.md` (behaviours, built-in systems). Replaces the earlier Thrower player, which suited one game only.

## 1 Intent
Make two things easy for any game made in Terra Forge:
1. **Motion control**: phones become motion controllers with no app to install, through the same pipeline as DropMotion (the PC's own Wi-Fi, a QR code, the controller page in the phone's browser, up to 8 phones, no internet needed while playing). Anyone can build their own motion game from the logic graph or C#.
2. **Multiplayer**: several players on one computer (shared screen or split screen), and online play hosted by a player, over Steam networking or a direct peer-to-peer connection.

Success: a new user starts from the Motion game template, joins two phones by QR code and has a tilt-to-roll game working in Play mode; then opens the Online template, presses Host on one PC and Join on another, and both see the same ball.

## 2 Goals, non-goals, anti-goals
Goals:
- One input system for every device: keyboard and mouse, gamepads and phones all become **players**, each reading the same named actions (Move, Look, Jump, Use, Point, Swing, Tilt).
- Motion actions from phones: Tilt (which way the phone leans), Swing (a flick or throw, with speed, direction and spin), Point (an on-screen pointer aimed by moving the phone), Shake, and buttons and a stick on the phone's screen. The game can also send back a buzz and short text to a phone.
- Phone controller layouts made in Terra Forge from ready-made parts (buttons, stick, swing area, tilt area, text), with presets.
- Local multiplayer: players join by pressing a button on their device or scanning the QR code; shared screen or split screen for 2 to 4 views.
- Online multiplayer, host and join, over Steam (lobbies, friend invites, Valve's relays) or direct peer to peer (same network found automatically; over the internet by a join code).
- Multiplayer in the logic graph and C# in plain words: who is playing, who owns what, which values are shared, where a rule runs.
- Test multiplayer inside Play mode on one computer: up to 4 pretend players in split views, with a slider that adds pretend lag.
- Lessons for both (section 8), and templates: Motion game, Couch party game, Online game.

Non-goals (this round):
- Dedicated servers, matchmaking with strangers, ranked play, cheat protection beyond the host checking inputs.
- Rollback netcode (for fighting games). The design leaves room for it later.
- Consoles.
- Phones on mobile data alone (they must join the PC's Wi-Fi, as in DropMotion).

Anti-goals (worse even if it works):
- A game that only works with one kind of device, because its rules read raw keys.
- Players' IP addresses shown to other players without them choosing it.
- Online play that changes a scene on the host's disk.
- Setup steps that need the command line.

## 3 Constraints
- Browsers only share motion sensors with a secure (HTTPS) page. DropMotion meets this with the PC's own hotspot, a small relay program that serves the controller page, a domain name, and a certificate renewed by a free GitHub workflow; the game ships a copy so the first start works offline. Hosting asks Windows for permission once (firewall rules, a hosts-file line, a scheduled task) and works only on PCs whose Wi-Fi can run Mobile Hotspot.
- Hosting a network is different on each system. Windows: Mobile Hotspot (as DropMotion does today), on Wi-Fi adapters that support it. Linux: NetworkManager can make the computer a Wi-Fi access point in shared mode, which hands out addresses and answers names through dnsmasq, on Wi-Fi cards whose driver supports access-point mode; it asks for an administrator password once. macOS: Apple offers no public way for an app to start a hotspot; Internet Sharing in System Settings only shares another connection (such as Ethernet) and can't be started by Terra Forge, so a Mac can't host its own network for phones.
- Phones on an existing Wi-Fi network can reach the PC over HTTPS with a name that has the PC's local address in it and a wildcard certificate, as Plex does with plex.direct. The phone needs internet to look the name up, and some routers block such names (DNS rebinding protection) until it is allowed.
- Terra Forge is open source, so a certificate's private key can never be in the repo. Each game (or each developer) uses its own domain and certificate.
- Steam networking: Steam Datagram Relay carries traffic over Valve's network, hides players' IP addresses, and supports peer-to-peer with `ConnectP2P` and `CreateListenSocketP2P`; it needs the game to be on Steam. The `steamworks` Rust crate (MIT or Apache-2.0) binds the Steamworks SDK, including networking sockets.
- Direct peer to peer: `iroh` (Rust, 1.0 released June 2026) connects devices by key, punches through home routers, and falls back to relays; its public relays are run by n0 and rate-limited, and the relay program is open source so it can be self-hosted.
- Play mode's fixed 60-step loop and `PlayWorld` (Play mode design, section 5).

## 4 Approaches
### Online
A. The host runs the game; other players send their inputs and receive what changed (host-authoritative). Gains: simplest to understand and to make correct; physics runs in one place; fits party and co-op games. Costs: the host's connection matters; fast competitive games feel a little behind.
B. Every computer runs the same simulation from shared inputs (lockstep). Gains: little data. Costs: needs exact determinism across machines; one slow player slows everyone.
C. Rollback. Gains: best for fighting games. Costs: hardest to build and to explain.
Recommended: A, with clients smoothing between updates. It covers most games and is the easiest to teach. Room is left for B and C later.

### Transports
- **Steam**: lobbies, friend invites and Valve's relays. Best for games on Steam.
- **Direct**: `iroh` for join codes over the internet, plus automatic discovery on the same network. Works without Steam, for itch.io games and testing.
- **Same computer**: pretend players for testing in Play mode.
All three sit behind one interface, so the game's rules don't change with the transport.

### Phones
A. Reuse DropMotion's pipeline (hotspot, relay, browser page, certificate). Gains: proven in RockSkipping across iPhone and Android, no app, no internet while playing. Costs: Windows-only hosting today; each game needs a domain and certificate.
B. A companion phone app. Gains: no certificate. Costs: players must install an app, which DropMotion avoids.
Recommended: A, as asked. The owner chose on 2026-12-19 to rewrite the core motion pipeline (relay, controller page, sensor maths) as open source inside Terra Forge (section 5). Mac and Linux are covered by the network modes in section 5.

## 5 Decided
### Where the phones connect (works on Windows, Linux and Mac)
`tf_motion` has three network modes behind one setup page, which picks the best one the computer can do and says why in plain words:

| Mode | Windows | Linux | Mac | Internet while playing | QR codes |
| --- | --- | --- | --- | --- | --- |
| PC hotspot: the computer makes its own Wi-Fi | Yes (Mobile Hotspot, as today) | Yes (NetworkManager), if the Wi-Fi card can | No | Not needed | Two: join the Wi-Fi, open the controller |
| Same Wi-Fi: phones and computer on the home or venue Wi-Fi | Yes | Yes | Yes | Needed for the name lookup | One: open the controller |
| Travel router: a small router kept with the game, set up once | Yes | Yes | Yes | Not needed | Two, from the router's own name and password |

- PC hotspot keeps DropMotion's offline promise and stays the first choice where it works. On Linux, the setup page asks once for the administrator password to start the hotspot and add the game's name to the hotspot's name lookup, and undoes both when asked.
- Same Wi-Fi is the way in on a Mac and the fallback everywhere. The phone opens a name with the computer's local address in it, covered by a wildcard certificate (the guided setup lets people set this up themselves). If the router blocks the name, the setup page says so and offers the other modes.
- Travel router: the setup page walks through adding one name entry to the router (many small travel routers allow this), then works offline like the hotspot.
- The relay itself (HTTPS and WebSocket in Rust) and the controller page are the same in every mode and on every system. macOS asks once to allow incoming connections; Linux usually needs nothing more.
- Phones on mobile data alone, or on a different network, can't join; the controller page says which network to join.

### Players and input
- New crate `crates/tf_input`: devices, players, named actions, bindings per device kind, and pretend devices for tests. No UI.
- A player is a slot (Player 1 to 8) with one device and a colour. Devices join by pressing any button (keyboard, gamepad) or scanning the QR code (phone). Rules read actions, never raw keys.
- Bindings are editable in a Controls page (Play mode's Inspector), with presets per device kind.

### Motion control (DropMotion pipeline)
- New crate `crates/tf_motion` (open source, the DropMotion core): the relay (an HTTPS and WebSocket server for up to 8 phones), the controller page (HTML and JavaScript served from the game), and turning phone sensor readings into Tilt, Swing, Point and Shake. Swing detection and Point aiming follow DropMotion's own maths, moved into Rust.
- Phone layouts: a small editor with parts (buttons, stick, swing area, tilt area, text line, player colour). Presets: Tilt only, Swing, Point and tap, Gamepad-like.
- Joining shows two QR codes in the 3D view and on the bottom bar: one joins the PC's Wi-Fi, one opens the controller page. A list shows each phone, its player colour and whether its motion sensors are allowed.
- Setup is a guided page: check the PC can run a hotspot, ask Windows for permission once, choose or set up the game's web address and certificate renewal. Each step checks itself. Undoing setup removes every change it made.
- Feedback to phones: buzz (vibrate) and a short text line, from the graph or C#.
- A **Motion control** player preset (Play mode design) and a **Motion game** template (Logic graph design) use all of this.

### DropMotion in Terra Forge (decided by the owner, 2026-12-19)
- The core pipeline (relay, controller page, sensor maths) is open source in `tf_motion`, so any Terra Forge game can use phones.
- Licence: the open source licence chosen in issue #45 should keep the core free while requiring changes to it to be shared, so it can't be taken closed (a file-level copyleft licence such as MPL-2.0 is one to check). Contributions from others would need a contributor agreement; check both when that issue is done.

### Multiplayer in the rules (graph and C#)
- Events: When a player joins, When a player leaves, When the host starts the game.
- Values: the players list, this player, player count, a player's colour and name.
- **Owner**: every thing has an owner (the host, or a player). Only the owner moves it; others see it follow.
- **Shared values**: a variable marked Shared is kept the same on every computer by the host (C#: `[Shared]`).
- **Where a rule runs**: Host only (default for game rules such as scoring), Everyone, or Owner only (for a player's own camera). Shown as a badge on the event node.
- Messages: send to everyone, to the host, or to one player.
- Make or remove things for everyone.
- Shared screen or split screen is a camera setting (Cameras system in the logic design).

### Online
- New crate `crates/tf_net`: sessions, host and join, sending inputs and changes at a fixed rate, smoothing, and the transports behind one interface. No UI.
- Host and Join is a page in Play mode's Inspector: Host on Steam, Host with a join code, Join by code, Join on this network. Joining shows a plain list: who is in, their connection quality as words (Good, Slow, Very slow).
- The host's game only changes in memory; nothing online writes to the scene files.
- Steam needs a Steam App ID; the page explains where to find it and stores none of the developer's passwords.
- Direct play over the internet shows the join code, never an IP address.

### Testing multiplayer in Play mode
- Pretend players: 2 to 4 local players, each in a split view, controlled one at a time (Tab switches) or by connected devices.
- Pretend lag and lost messages sliders, so online problems show up while editing.
- A Network panel in plain words: what's shared, how much is sent, who owns what.

### Problems
- A phone that loses connection keeps its player slot for 60 seconds and rejoins with the same colour.
- A player who drops out of an online game: their things go to the host; the rules get When a player leaves.
- If the hotspot can't start, the setup page says why in plain words and what to try.

## 6 Data flow
```
 phones --Wi-Fi--> tf_motion relay --actions--> tf_input players --> logic graph / C# (tf_play)
 gamepads, keyboard ------------------------------^                         |
                                                                            v
 online: clients send inputs --> host's tf_net --> host runs the step --> changes --> clients smooth and draw
```

## 7 Exports
- Unity and Godot exports keep using their own engines' input and networking; this design is for games run by Terra Forge's own runtime. The phone pipeline could later ship as a Unity package, as DropMotion does for RockSkipping.

## 8 Built-in lessons
Motion track:
1. Set up phones: run the setup page. Checks: hotspot ready, web address ready.
2. Join your phone: scan both QR codes. Checks: a phone joined, motion allowed.
3. Tilt to roll: use the Motion game template to roll a ball. Checks: the ball moved by tilt.
4. Swing to throw: add a When swung event that throws something. Checks: a swing threw it.
5. Point and tap: point at a target and tap. Checks: target hit.
6. Your own layout: add a button to the phone page and use it.

Multiplayer track:
1. Two players, one screen: join a gamepad and a keyboard. Checks: two players moving.
2. Split the screen. Checks: two views.
3. Scores for each player: use the Score system per player.
4. Pretend online: turn on pretend players and lag; see what follows the host.
5. Shared values and owners: make a shared score.
6. Play online: host with a join code on one PC, join from another.

## 9 Build steps
1. `tf_input`: players, actions, bindings, keyboard, mouse, gamepads (`gilrs`), pretend devices. Used by Play mode from its first release.
2. `tf_motion`: relay, controller page, sensor maths, QR join, layouts, feedback; network modes in this order: PC hotspot on Windows, Same Wi-Fi (all systems), PC hotspot on Linux, Travel router.
3. Local multiplayer: join flow, split screen, per-player systems.
4. `tf_net` with the Same computer transport: owners, shared values, where rules run, pretend lag, Network panel.
5. Direct transport with `iroh` and same-network discovery.
6. Steam transport with the `steamworks` crate: lobbies, invites, relays.
7. Templates and both lesson tracks.

## 10 Done tests
- The same rule works with a keyboard, a gamepad and a pretend phone (actions, not keys).
- Recorded phone sensor data turns into the same Tilt, Swing and Point values as DropMotion's for the same recording.
- Eight pretend phones join, leave and rejoin with their colours kept.
- With two pretend players over the Same computer transport and 150 ms of pretend lag, both end with the same positions and shared values as the host.
- A Host only rule runs once per step on the host and never on clients.
- No IP address appears in any page or message the players see.
- The setup page picks PC hotspot on Windows and Linux when the card allows it, and Same Wi-Fi on a Mac.
- Hosting setup can be undone and leaves nothing behind (checked on a Windows test machine, reported as not checked if CI can't).

## 11 Decided by the owner (2026-12-19)
1. DropMotion: the core pipeline is open source in Terra Forge (section 5).
2. Online: direct play first (join codes and same-network discovery), Steam right after.
3. Phones: each game sets up its own web address and certificate once, with a guided page.
