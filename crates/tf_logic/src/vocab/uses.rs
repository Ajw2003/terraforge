//! Where to use each box: the second line of every hover note, after what
//! the box does. A test checks every box has one.

use super::Op;

impl Op {
    /// When this box is the one to reach for, in one or two plain sentences.
    pub fn use_when(self) -> &'static str {
        match self {
            // ---- When ----
            Op::PlayStarts => {
                "Setting things up once: starting values, the first screen, a timer for the whole game."
            }
            Op::WhenMade => "Setting up a thing's own values before any rules ask it for them.",
            Op::WhenShown => "Starting a sound or a timer again when a thing comes back.",
            Op::WhenHidden => {
                "Pausing what a thing does while it is out of the game: its sounds, its timers."
            }
            Op::WhenDestroyed => {
                "An enemy that drops a coin or adds to the score when it is destroyed."
            }
            Op::SaveInt => {
                "A high score, the last level reached or coins collected, kept for the next time the game opens."
            }
            Op::SaveFloat => {
                "Settings with a point in them, like the music volume or the mouse speed."
            }
            Op::SaveString => {
                "The player's name, or one of your structs turned into text for a save slot."
            }
            Op::LoadInt => {
                "Reading the high score or the level reached when play starts, with 0 the first time."
            }
            Op::LoadFloat => {
                "Reading a setting back when play starts, with its normal value as Default."
            }
            Op::LoadString => "Reading back the player's name or a save slot.",
            Op::HasSaved => {
                "Telling the first time the game is played from a game that was played before, or whether a save slot is used."
            }
            Op::DeleteSaved => "Emptying one save slot, or a Reset high score button.",
            Op::DeleteAllSaved => {
                "A Start again from nothing button that forgets everything the game saved."
            }
            Op::ToJson => {
                "A save slot: turn the struct that holds the level, health and position into text, then Save string it."
            }
            Op::FromJson => {
                "Loading a save slot: Load string the text, then turn it back into your struct."
            }
            Op::SetColour => {
                "A thing that flashes red when it is hit, or a switch that turns green when it is on."
            }
            Op::SetSunColour => "A sunset or a dark, blue night that the game brings on.",
            Op::SetSunBrightness => {
                "A storm that darkens the day, or the lights going out in a horror game."
            }
            Op::PlayEffect => {
                "Sparks when a sword hits, a puff of smoke when an enemy is destroyed, a glow on a pickup."
            }
            Op::StopEffects => {
                "Putting out a fire, or stopping smoke when a machine is switched off."
            }
            Op::ClipEnds => {
                "Dealing the damage when a sword swing finishes, or going on after a wave."
            }
            Op::PlayClip => {
                "A wave when the player presses a key, a sword swing, a dance on a win."
            }
            Op::CrossfadeClip => "Moving smoothly into a clip, like slowing from a run into a bow.",
            Op::StopClip => "Ending a looping clip, like a dance, so the character walks again.",
            Op::SetClipSpeed => "Slow motion, or a character that tires and moves slower.",
            Op::IsClipPlaying => "Not starting a swing again while one is still going.",
            Op::PlaySoundLooping => "Music for a level, an engine's hum, rain on a roof.",
            Op::StopSound => "Stopping the music at the menu, or an engine when its car stops.",
            Op::SetSoundVolume => {
                "Quieter music when a menu opens, or an engine that gets louder up close."
            }
            Op::SetSoundPitch => "An engine that rises as it goes faster, or a slow-motion moment.",
            Op::IsSoundPlaying => {
                "Starting the music only once, or waiting for a voice line to end."
            }
            Op::LoadScene => {
                "Going to the next level when the player reaches the exit, or back to the menu scene."
            }
            Op::SceneName => {
                "Rules shared by several levels that act a little differently in each, or saving which level was reached."
            }
            Op::StartRepeatingTimer => {
                "Something that happens again and again: a spawner every 3 seconds, a clock that ticks."
            }
            Op::StopTimer => "Stopping a spawner, or a countdown that is no longer needed.",
            Op::SetRulesOn => {
                "Switching a thing's behaviour off for a while, like an enemy that stops chasing when stunned."
            }
            Op::RulesOn => "Checking whether a behaviour is switched on before relying on it.",
            Op::WaitUntil => {
                "Waiting for something to happen in the middle of a chain: until the door is open, until the score reaches 10."
            }
            Op::StopWaiting => {
                "Calling off what was planned: a stunned enemy stops its attack that was waiting to land."
            }
            Op::EveryFrame => {
                "What only needs to look smooth: a camera that eases after the player, a spinning coin, a pause menu that waits for a key while Game speed is 0."
            }
            Op::AfterEveryStep => {
                "Following something after it has moved this step: a camera or a name tag that stays on a moving thing."
            }
            Op::GameSpeed => {
                "Showing whether the game is paused, or slowing a timer with the game."
            }
            Op::SetGameSpeed => {
                "Pause menus (0 to stop, 1 to go on), slow motion when something big happens."
            }
            Op::EveryStep => {
                "Anything that must keep happening, like moving a thing a little each step or checking a distance. Keep it light: it runs 60 times a second."
            }
            Op::KeyPressed => "Controls on the keyboard: jump on Space, open a door on E.",
            Op::KeyReleased => "Ending something a held key started, like stopping a charge-up.",
            Op::SomethingEnters => {
                "On a trigger zone: a coin picked up, a checkpoint reached, a door that opens as you walk up."
            }
            Op::SomethingLeaves => {
                "On a trigger zone: closing the door again, stopping a sound when the player walks away."
            }
            Op::SomethingTouches => {
                "On a solid thing: a ball hitting a wall, an enemy bumping the player, a crash that only hurts above a set Speed, sparks at the Point."
            }
            Op::SomethingStopsTouching => {
                "On a solid thing: a pressure plate that lifts when nothing stands on it, leaving the ground for a jump."
            }
            Op::TimerEnds => {
                "Doing something later without waiting in a chain: a bomb that goes off, a round that ends."
            }
            Op::MessageArrives => {
                "Letting one set of rules start another: a switch on one thing opening a door on another."
            }
            Op::ButtonPressed => "Buttons on your Menus and HUD screens: Play, Pause, Shop.",
            // ---- Do ----
            Op::MoveBy => {
                "Moving a thing a little at a time, from Every step, or a jump in one go."
            }
            Op::SetPosition => {
                "Putting a thing in a set place: back to a checkpoint, onto a spawn point."
            }
            Op::Push => "Things that physics moves: kicking a ball, a jump pad.",
            Op::ShowText => {
                "Short messages to the player, and checking a value while you build: Join text then Show text."
            }
            Op::SendMessage => {
                "Telling other rules that something happened, without them needing to know who did it."
            }
            Op::ShowScreen => "Opening a menu or HUD screen: Pause, Game over, a shop.",
            Op::HideScreen => "Closing a screen when it is done.",
            Op::StartTimer => {
                "Starting something that ends later: When a timer ends with the same name picks it up."
            }
            Op::StopPlay => "Ending the game from the rules, like after Game over.",
            Op::Destroy => {
                "Things that are used up: a coin picked up, a broken crate, an enemy beaten."
            }
            Op::Hide => {
                "Things that go away and come back: a door that opens, a power-up waiting to respawn."
            }
            Op::Show => "Bringing back what Hide hid: the door closing, the power-up respawning.",
            Op::PlaySound => {
                "A sound when something happens: a coin chime, a jump, a door creak. Make one in Sound mode."
            }
            // ---- Decide and wait ----
            Op::If => {
                "Any choice: only when the player has the key, only if the score is high enough."
            }
            Op::Repeat => {
                "Doing something a set number of times in one go, like placing 5 coins. For something spread over time, use a timer or Wait."
            }
            Op::Wait => {
                "A pause in the middle of a chain, like a door that closes 3 seconds after it opens."
            }
            Op::While => {
                "Repeating until something changes in the same step, like halving a number until it is small. To keep checking over time, use Every step instead: a While that never ends pauses play."
            }
            Op::ForEach => {
                "Doing something to every item of a list or array: every enemy, every coin left."
            }
            Op::Break => "Stopping a loop early once you have found what you looked for.",
            Op::Continue => "Skipping one item of a loop, like an enemy that is already beaten.",
            // ---- Variables ----
            Op::GetVariable => {
                "Reading a field, like the score, or a local variable you made earlier in this chain."
            }
            Op::SetVariable => {
                "Giving a variable a new value: score back to 0, a field holding the thing you picked up."
            }
            Op::ChangeVariable => "Adding to a running total: score += 10, health += 5.",
            Op::TakeFromVariable => "Taking away from a total: health -= damage.",
            Op::CountUp => "Counting events one at a time: coins++, jumps++.",
            Op::CountDown => "Counting down one at a time: lives--.",
            Op::LocalVariable => {
                "A working-out step you use more than once in one go, like the distance to the player this step. For anything that should last, like a score, use a field instead."
            }
            // ---- Values ----
            Op::Int => "Counts and whole amounts: 3 lives, 10 points, 5 times.",
            Op::Number => {
                "Amounts with a fraction: 2.5 metres, 0.5 seconds, a speed. Most numbers in Unity are floats."
            }
            Op::Double => {
                "Rarely needed in a game: long sums that need extra digits, like money added up over hours."
            }
            Op::YesNo => "Switching an If or a setting on or off by hand.",
            Op::Text => "Words to show, and names to compare.",
            Op::Char => "One letter at a time: a grade, a key in a code.",
            Op::MakePosition => {
                "A place to put something, or a direction and distance to move it by."
            }
            Op::PositionParts => "Reading one part of a position, like how high a thing is (Y).",
            Op::Me => "Acting on the thing these rules are on: move me, where am I.",
            Op::ThePlayer => "Anything about the player: where they are, how far away.",
            Op::Nobody => {
                "Emptying a Thing variable, or checking if one is empty with Is the same as."
            }
            Op::PositionOf => "Where a thing is right now: the player, another thing, this thing.",
            Op::Distance => {
                "How close two things are: open the door when the player is within 3 metres."
            }
            Op::IsPlayer => {
                "In When something enters: only react to the player, not to a ball rolling in."
            }
            Op::Random => {
                "Variety: a random spot to spawn, a random wait. The same game picks the same numbers each time, so play is easy to test."
            }
            Op::SecondsPlayed => {
                "Times and clocks: how long the player took, something that happens after a minute."
            }
            // ---- Math ----
            Op::Add => {
                "Totals and moving positions: score + 10, position + direction. With text, use it to join words."
            }
            Op::Subtract => {
                "Differences: health - damage, the direction from one position to another."
            }
            Op::Multiply => "Scaling: speed * seconds, points * 2.",
            Op::Divide => {
                "Sharing out and averages. Watch out: two ints give an int, so make one a float when you want the fraction."
            }
            Op::Remainder => {
                "Every so often: every 3rd coin is gold when count % 3 == 0. Also wrapping round, like turns % 4."
            }
            Op::Negate => "Turning a direction round, or a gain into a loss.",
            Op::Scale => "A direction times a speed: the forward direction * 5 to move 5 metres.",
            // ---- Compare and logic ----
            Op::IsEqual => {
                "Checking for an exact match: an int count, a name, a thing. For floats, Is at least or Is at most is usually safer."
            }
            Op::IsNotEqual => "Doing something only when a value has changed or is not empty.",
            Op::IsMore => "Thresholds: score > 100, height > 10.",
            Op::IsLess => "Limits: health < 1, distance < 3.",
            Op::AtLeast => {
                "Thresholds that include the value itself: score >= 100 wins at exactly 100."
            }
            Op::AtMost => "Limits that include the value itself: lives <= 0 is game over.",
            Op::Not => "Flipping a check: when the door is not open.",
            Op::And => "Needing two things at once: has the key and is near the door.",
            Op::Or => "Either of two things: pressed E or pressed Space.",
            Op::PickOne => {
                "Choosing a value without splitting the chain: the text \"You win\" or \"Try again\"."
            }
            // ---- Text ----
            Op::Join => {
                "Messages with values in them: \"Score: \" and the score. Join several in a row for longer text."
            }
            // ---- Convert ----
            Op::ToInt => {
                "Making a whole number from a float, like a score from a distance. For rounding to the nearest, add 0.5 first."
            }
            Op::ToFloat => "Getting a fraction from ints: (float)coins / total.",
            Op::ToDouble => "Feeding an int or float into something that needs a double.",
            Op::ToText => {
                "Putting a value into a string field or comparing it as text. Join text does this by itself."
            }
            Op::ReadInt => "Text from a screen's text box that should be a whole number.",
            Op::ReadFloat => "Text from a screen's text box that should be a number.",
            // ---- Lists and arrays ----
            Op::NewList => {
                "Starting a list to fill up while playing: picked-up items, enemies in range. Keep it in a field to use it in other chains."
            }
            Op::ListAdd => "Collecting things as they happen: add each coin picked up to a list.",
            Op::ListInsert => {
                "Putting something in a set place, like the front of a queue (number 0)."
            }
            Op::ListRemove => "Taking out a thing you know, like an enemy that left the zone.",
            Op::ListRemoveAt => "Taking out by place, like the first in a queue (number 0).",
            Op::ListClear => "Starting a list over, like at the start of a round.",
            Op::ListCount => {
                "How many there are: enemies left, items carried. The last item's number is Count - 1."
            }
            Op::ListContains => {
                "Checking for something before you act: has the player got the key?"
            }
            Op::ListIndexOf => "Finding where something is in a list, or -1 if it isn't there.",
            Op::GetItem => {
                "Reading one item by its number: the first (0), or the one a Repeat's i is on."
            }
            Op::SetItem => "Changing one slot by its number, like a score in a high-score table.",
            Op::NewArray => {
                "A fixed number of slots that won't grow: 4 doors, 8 seats, a 10 by 10 grid stored in 100 slots."
            }
            Op::ArrayLength => "Looping over an array with Repeat: the last slot is Length - 1.",
            // ---- Phones ----
            Op::PhoneJoins => "Giving each phone a player or a colour as it joins.",
            Op::PhoneLeaves => {
                "Tidying up when a phone drops out: pause, or hand its player to the computer."
            }
            Op::PhoneSwung => "Swing controls: a bat, a sword, a golf club.",
            Op::PhoneShaken => "Shake controls: rolling dice, shaking a tree.",
            Op::PhoneThrows => "Throwing games: bowling, darts, a fishing cast.",
            Op::PhoneButtonPressed => "Buttons on the phone's screen: jump, fire.",
            Op::PhoneButtonReleased => "Ending what a held phone button started.",
            Op::BuzzPhone => "Feedback on the phone: a hit, a goal, a warning.",
            Op::RecentrePhone => "When the player has turned to face another way.",
            Op::PhoneTilt => "Steering by leaning the phone: a marble, a car, a plane.",
            Op::PhoneTwist => "Turning like a key or a steering wheel.",
            Op::PhoneTurn => "Aiming left and right by turning the phone like your head.",
            Op::PhonePointer => "Pointing at the screen like a remote: menus, aiming.",
            Op::PhoneSwingSpeed => "Power that depends on how hard the swing is.",
            Op::PhoneStick => "Moving with the on-screen stick instead of tilting.",
            Op::PhoneButtonHeld => "Doing something while a phone button is held: run, charge.",
            Op::PhoneJoined => "Checking a player's phone is still there before using it.",
            Op::PhonesJoined => "Starting only when enough players have joined.",
            // ---- Unity's library ----
            Op::DebugLog => {
                "Checking what your rules are doing while playing: write a variable's value each time something happens."
            }
            Op::MakeVector2 => {
                "A point on a screen, a 2D direction, or a size with a width and height."
            }
            Op::Vector2Parts => {
                "Reading one part of a Vector2, like its x to see how far right it points."
            }
            Op::MakeColor => "A colour to keep in a field or a list, or to fade between with Lerp.",
            Op::ColorParts => "Reading one part of a colour, like a to see how see-through it is.",
            Op::VectorLength => {
                "How far apart two positions are: the length of one minus the other. Distance does this in one box."
            }
            Op::Normalize => {
                "A direction to move along at your own speed: the direction to the player, times a speed."
            }
            Op::Dot => {
                "Checking whether something is in front or behind: a positive dot with the forward direction is in front."
            }
            Op::Cross => {
                "Finding the direction at right angles, like sideways from a forward direction and up."
            }
            Op::Abs => "How far apart two numbers are, either way round: Abs of A minus B.",
            Op::Min => {
                "Keeping a value from going over a limit: Min of health + 10 and the most health."
            }
            Op::Max => "Keeping a value from going under a limit: Max of score - 5 and 0.",
            Op::Clamp => "Keeping health, a volume or a speed inside a range in one box.",
            Op::Round => "Showing a tidy number while keeping it a float.",
            Op::Floor => "Snapping to a grid, or counting whole seconds that have passed.",
            Op::Ceil => "Counting whole seconds left on a timer, so 0.2 seconds still shows as 1.",
            Op::RoundToInt => {
                "Turning a float into the nearest int, like a score worked out with a multiplier."
            }
            Op::FloorToInt => {
                "Turning a float into an int by dropping the fraction, like seconds played as a whole number."
            }
            Op::Sqrt => "Working out a length from a squared length, or curves that slow down.",
            Op::Pow => {
                "Growing amounts, like points that double each level: 2 to the power of the level."
            }
            Op::Sin => "Bobbing and swaying: Sin of Seconds played moves smoothly up and down.",
            Op::Cos => "Going round in a circle, with Sin: Cos for X and Sin for Z.",
            Op::Lerp => {
                "Smooth fades and slides: a colour fading out, a door sliding open over a second."
            }
            Op::MoveTowards => {
                "Moving at a steady speed to a target and stopping on it, from Every step."
            }
            Op::Pi => "Working with angles: a full turn is 2 PI radians.",
            Op::TextLength => "Checking a typed name isn't empty or too long.",
            Op::ToUpper => "Comparing text without caring about capitals, or shouting a message.",
            Op::ToLower => "Comparing text without caring about capitals.",
            Op::TextContains => "Checking a name or a message for a word.",
            Op::Replace => "Filling a word into a sentence, or tidying text up.",
            Op::Substring => "Taking the first letter of a name, or the start of a long message.",
            Op::TextWithValues => {
                "Writing a line with values in it, like \"Score: {score}  Lives: {lives}\", without a Join box for each part."
            }
            Op::ListSort => {
                "Ordering high scores, or finding the smallest value as the first item."
            }
            Op::ListReverse => {
                "Turning a sorted list into biggest first, like high scores from the top."
            }
            // ---- Your own methods, enums and structs ----
            Op::Method => {
                "Work you do in more than one place, like giving a bonus or resetting a level: write it once, then Call it."
            }
            Op::Call => "Running one of your methods from a When chain or another method.",
            Op::Return => "Giving back the answer of a method, or leaving a chain early.",
            Op::Switch => {
                "Choosing between several ways by one value, like doing something different for each weapon."
            }
            Op::EnumValue => {
                "Setting or checking a state by name, like Weapon.Bow or GameState.Paused."
            }
            Op::NewStruct => {
                "Keeping values that go together as one, like an enemy's name, health and speed."
            }
            Op::StructFields => "Reading one part of a struct, like an enemy's health.",
            Op::SetStructField => {
                "Changing one part of a struct in a variable, like taking 10 off the boss's health."
            }
            // ---- Things and turning ----
            Op::SetRotation => {
                "Putting a thing straight back, or facing it a set way when play starts, like a door shut at 0 degrees."
            }
            Op::Turn => {
                "Spinning a coin or a fan in Every step (Y times Seconds), or turning a door open by 90 degrees."
            }
            Op::LookAt => {
                "A turret, a guard or an eye that keeps facing the player: Look at the player's position."
            }
            Op::SetSize => {
                "Growing a power-up, shrinking a pickup as it is collected, or a pulse that swells and shrinks."
            }
            Op::RotationOf => {
                "Remembering how something pointed, to put it back later, or passing a thing's rotation to Turn a position."
            }
            Op::Directions => {
                "Moving a thing the way it points: Forward times a speed into Move. Right for sidestepping, Up for jumping."
            }
            Op::SizeOf => {
                "Checking how big something has grown, like stopping a balloon at size 3."
            }
            Op::NameOf => {
                "Telling which thing touched this one, or showing a name in the log or on a screen."
            }
            Op::EveryCopyOf => {
                "Doing something to every coin, enemy or door at once: For each over the list, or Count of list to see how many are left."
            }
            Op::FindByName => {
                "Reaching one particular thing from the scene's rules, like the Exit door, without putting rules on it."
            }
            Op::MakeRotation => {
                "Giving Set rotation a facing in degrees: Y is turning left and right, X is tipping forward, Z is leaning sideways."
            }
            Op::RotationAngles => {
                "Reading how far a thing has turned, like checking a door has opened past 80 degrees."
            }
            Op::TurnPosition => {
                "Working out where something is from a thing's point of view, like a spot 2 metres in front of it."
            }
            Op::CombineRotations => {
                "Adding a turn to a facing, like tilting a facing by 30 degrees more."
            }
            Op::LookRotation => {
                "A facing along a direction you have, like the way something is moving, for Set rotation."
            }
            Op::SendMessageTo => {
                "Telling one thing what happened, without knowing its rules: \"Hit\" with the damage to what a bullet touched, \"Open\" to the door a lever belongs to."
            }
            Op::IsKeyHeld => {
                "Your own controls in Every step: while Space is held, Push the jetpack up; while Mouse1 is held, aim."
            }
            Op::KeyWentDown => {
                "Doing something once per press inside Every step, like Unity's Update: when R went down, reload."
            }
            Op::KeyWentUp => {
                "Ending something when a key is let go: stop charging a jump, fire a held bow."
            }
            Op::IsMouseButtonHeld => {
                "Holding to fire or to drag: while button 0 is held, shoot every few steps."
            }
            Op::MousePosition => {
                "Pointing at things on screen with the mouse free: a cursor, picking a spot in a strategy game. Tab frees the mouse while playing."
            }
            Op::MouseMovement => {
                "Turning something with the mouse yourself: a turret that follows the mouse, a camera of your own."
            }
            Op::MouseWheel => "Zooming or switching weapons with the wheel.",
            Op::Axis => {
                "Smooth movement and steering: Horizontal times speed for a car's turning, Vertical for its throttle, as most Unity tutorials do."
            }
            Op::AxisRaw => {
                "Movement that starts and stops at once: grid steps, a 2D platformer that should feel snappy."
            }
            Op::MoveInput => {
                "Moving your own character or a vehicle: Move input times speed, so walking diagonally isn't faster."
            }
            Op::IsInputButtonHeld => {
                "Controls by meaning instead of by key: Fire1 works with the mouse and with Control, Jump with Space."
            }
            Op::InputButtonWentDown => {
                "One shot per press of Fire1, one jump per press of Jump, inside Every step."
            }
            Op::InputButtonWentUp => "Letting go of a charged shot or a held jump.",
            Op::VelocityOf => {
                "Speedometers and checks: is the ball still moving, how fast was the player falling when they landed."
            }
            Op::SetVelocity => {
                "Movement you control exactly, like a hovercraft or a thrown ball, or stopping something dead by setting zero."
            }
            Op::AddForce => {
                "Engines and wind with Force, jump pads and explosions with Impulse or VelocityChange, a car's throttle with Acceleration."
            }
            Op::SpinOf => "Checking whether a wheel or a coin is still spinning.",
            Op::SetSpin => {
                "Spinning a thrown axe or a wheel, or stopping something tumbling by setting zero."
            }
            Op::UseGravity => {
                "Floating pickups, things that hang until shot, low-gravity zones turned on and off."
            }
            Op::MassOf => {
                "Pushing with the same feel whatever the weight: multiply a force by the mass."
            }
            Op::CastRay => {
                "Guns that hit what they point at, checking for ground under the feet, line of sight between an enemy and the player, laser pointers."
            }
            Op::ThingsNear => {
                "Explosions that push everything close by, pickups that pull coins in, an enemy that notices what is around it."
            }
            Op::LayerOf => {
                "Telling enemies from walls when a ray hits something: check whether its layer is Enemy."
            }
            Op::SetLayer => {
                "A ghost power that walks through walls, a dead enemy that the player's bullets stop hitting."
            }
            Op::LayerNamed => {
                "Comparing with Layer of, or giving Set layer and Layers pass through a layer by its name."
            }
            Op::LayerMask => {
                "A ray that only looks for the ground under the feet, an explosion that only pushes enemies."
            }
            Op::IgnoreLayers => {
                "Bullets that pass through their own team, a door that lets the player through once a key is found."
            }
            Op::CallOn => {
                "Letting the other thing decide: a bullet calls TakeDamage(10) on what it hits, and the enemy's own method takes the health, plays the hurt sound and checks for 0."
            }
            Op::FieldOf => {
                "A health bar or a check on another thing: is the door's locked true, how much health has the enemy the player touched got left."
            }
            Op::SetFieldOf => {
                "Damage, pickups and switches: take 10 from the health of the thing a bullet touched, or set a door's locked to false from a lever."
            }
            Op::MakeCopy => {
                "Shooting: a copy of a bullet at the gun's position, then Push the Copy forward. Spawning enemies or coins when a timer ends."
            }
            Op::AttachTo => {
                "Picking something up: attach a torch to the player. A sword in a hand, a rider on a horse, a lid on a chest."
            }
            Op::Detach => "Dropping what the player carries, or throwing it: let go, then Push it.",
            Op::WalkPlayer => {
                "Your own player controller: work out a velocity from the keys in Every step and walk with it. A new project's The player rules show one."
            }
            Op::IsOnGround => {
                "Jumping only from the ground, landing sounds, and animations for falling."
            }
            Op::JumpSpeed => {
                "The Jump of Walk the player, when a jump starts. Double it for a jump pad."
            }
            Op::PlayerFacing => {
                "Turning the character smoothly towards where it walks, a little each step."
            }
            Op::SetPlayerFacing => {
                "Facing where the player walks, or where the mouse points, or a set way after a cutscene."
            }
            Op::PlayAnimation => {
                "Picking Idle, Walk, Run, Jump or Fall from how fast the player moves and whether it is on the ground."
            }
            Op::SetAnimationSpeed => {
                "Playing the walk as fast as the feet move, so they don't slide; slow motion."
            }
            Op::PlayingAnimation => {
                "Checking what the character is doing, such as only landing from Fall."
            }
            Op::StrideOf => {
                "Matching the animation speed to the walking speed: speed divided by stride."
            }
            Op::Atan2 => {
                "Turning to face the way something moves, or towards the mouse on a 2D screen."
            }
            Op::MoveTowardsAngle => {
                "Turning a little each step towards an angle, the short way round."
            }
            Op::Rad2Deg => {
                "Turning Atan2's radians into degrees for Set facing and Rotation from angles."
            }
            Op::ClampLength => {
                "Keeping two keys held together from walking faster than one: clamp the input to 1."
            }
            Op::ParentOf => {
                "Checking whether something is already being carried, and by what, before picking it up."
            }
        }
    }
}
