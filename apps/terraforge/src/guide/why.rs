//! A "Why" line under a step's words: the reason for the step, for people
//! who learn best knowing why they do something, not only what. The Guide
//! panel shows it under the step's words. Guides without a list here show
//! no Why line; `guide/tests.rs` checks every step of a guide that has one
//! gets one, and that each is short.

/// The Why line of each step of a guide, in order, or None.
pub fn why(id: &str) -> Option<&'static [&'static str]> {
    Some(match id {
        "phone_ready" => &[
            "Starting empty means every rule in your games is one you made, so you know what each part does.",
            "Flat ground keeps balls still until your rules move them, and makes it easy to see where things go.",
            "The free camera has no body that walks, so only your boxes move things. It also shows the game from where you look.",
            "A new scene's player walks by boxes made for you. The free camera can't walk, so those rules would stop play. Without them, nothing moves unless you say so.",
            "A pretend phone sends the same tilt, twist, swing and pointer as a real one, so you can make and try games with no phone in your hand.",
        ],
        "phone_marble" => &[
            "A ball rolls, so it can show which way the phone leans. The name lets you find it again in lists.",
            "Pushed by physics lets the marble roll, fall and bump into things on its own. Your rules only push it.",
            "Rules on a model go with it. These ones say what the marble does while you play.",
            "Every step runs 60 times a second, so whatever comes after it keeps happening while you play.",
            "Add force pushes a thing that physics moves, the way a hand would.",
            "Phone tilt says how far the phone leans, as an arrow. Leaning more makes a longer arrow.",
            "Then to Go says when: every step. Move to Force says which way: the way the phone leans.",
            "VelocityChange adds speed straight away, whatever the marble weighs, so a small lean is enough to see it roll.",
        ],
        "phone_marble_goal" => &[
            "The goal is where the marble has to get to.",
            "A wide goal is easier to roll into, so the game is fun to play while you learn.",
            "Some distance makes the game a challenge: you have to steer to get there.",
            "A trigger zone is a shape things pass into instead of bumping, and it tells its rules when something comes in.",
            "These rules go with the goal, so they run when something reaches it.",
            "When something enters runs when the marble rolls in. Show text puts words on the screen.",
            "The link says: when something enters, show the text.",
            "The words are what the player sees when they win.",
        ],
        "phone_marble_wall" => &[
            "Trying it now shows the goal from part 2 works before you add more.",
            "A game needs something in the way, so you have to steer.",
            "A long thin wall blocks the way without hiding the goal.",
            "Between the marble and the goal, the wall makes you steer round it.",
            "The goal already shows You win. A buzz goes with those words.",
            "Buzz phone shakes a real phone, so you feel the win in your hand.",
            "The link says: after the words show, buzz.",
            "Lean right and Tip away are what a real phone sends when you tilt it.",
        ],
        "phone_safe" => &[
            "A long thin box shows which way it points, unlike a round shape. That is what makes it a needle.",
            "Long in one direction and thin in another, so you can see it turn.",
            "Games in one scene sit side by side. Room around the needle keeps it from bumping another game's things.",
            "Rules on a model go with it. These ones turn the needle while you play.",
            "Every step runs 60 times a second, so the needle is pointed again and again while you play.",
            "Set rotation points a thing a new way, all at once.",
            "Rotation from angles builds a way to point from degrees, which are easy to think in.",
            "Every step says when to point the needle, and Rotation from angles says which way.",
        ],
        "phone_safe_twist" => &[
            "These are the needle's rules from part 1, ready for more boxes.",
            "Phone twist says how far the phone is turned like a key, from -1 to 1.",
            "Times multiplies, so it can turn the twist into degrees.",
            "The twist goes through Times into Y, the angle around the up and down line, so the needle turns flat like a dial.",
            "A full twist is 1, and 1 times -90 is a quarter turn. The minus makes the needle turn the same way as your hand.",
            "Held upright, leaning the pretend phone right twists it like a key.",
        ],
        "phone_safe_door" => &[
            "The door is what the safe keeps shut. Hiding it is how it opens.",
            "Wide and tall, so it looks like a door.",
            "Beside the needle, so you can watch both while you play.",
            "These rules go with the door, so they can hide it.",
            "When a phone button is pressed waits for A on the phone.",
            "If picks one of two ways: Yes or No.",
            "Hide takes the door away: that is the safe opening.",
            "Buzz phone shakes a real phone, so you feel that it was the wrong spot.",
        ],
        "phone_safe_open" => &[
            "These are the door's rules from part 3, with its four boxes.",
            "When A is pressed, If decides. Yes hides the door, No buzzes so you know to try again.",
            "If needs a yes or no. These next boxes work it out from the twist.",
            "Take away gives how far the twist is from the secret spot.",
            "Abs drops the minus, so too far left and too far right count the same.",
            "Is less than says yes when that distance is small enough.",
            "The twist goes in, the secret spot is taken away, and the minus is dropped.",
            "Close enough makes the yes that If needs to hide the door.",
        ],
        "phone_safe_spot" => &[
            "These are the door's rules from part 4, with every box linked.",
            "0.5 is a little right of straight: the secret spot.",
            "0.15 says how near the spot counts. Smaller is harder.",
            "Twisting moves the needle, so you can see where the spot is.",
            "Hold A is the A button on a real phone's screen. Twisting a real phone works the same as the slider.",
        ],
        "phone_bell" => &[
            "A new patch keeps this game apart from the others. Pushed by physics lets gravity pull the puck back down after each swing.",
            "Up high, the bell is only reached by a hard swing. As a trigger zone, it notices the puck flying in without stopping it.",
            "When a phone is swung runs once for each flick. Velocity change gives the puck speed at once, like a hit, however heavy it is.",
            "Strength is 0 to 1, from a gentle flick to a hard one. Times turns it into metres a second, and Position points that speed straight up.",
            "The bell's own rules notice the puck coming in and say Ding, with a buzz you can feel.",
            "The Swing button makes one hard flick. On a real phone, how hard you swing sets how high the puck goes.",
        ],
        "phone_aim" => &[
            "The board is what you aim at. Growing a box grows it from its middle, so half sinks into the ground until you move it up.",
            "Moved by logic means your rules place it each step, and it still touches things, so targets will notice it.",
            "These rules move the aim while you play.",
            "Set position needs a place in the world. Starting from the board's position keeps the aim on the board wherever you put it.",
            "Pointer X goes from 0 at the left to 1 at the right. Lerp turns it into -4 to 4 metres: from the board's left to its right.",
            "Position of gives the spot a thing stands on, its bottom middle. So Y goes from the board's foot, 0, to near its top. Z brings the aim out in front.",
            "Turning the phone moves the pointer across, and tipping it moves it up, the same as Turn right and Tip away.",
        ],
        "phone_targets" => &[
            "A trigger zone lets the aim pass in, and tells the target's rules when it does.",
            "When something enters runs when the aim touches. Buzz phone comes first, because Destroy stops this target's rules.",
            "Copies keep the rules of the one they came from, so you make one target's rules and get all of them.",
            "The aim pops what it touches, so the game is pointing well. A timer or a score can come next.",
        ],
        _ => return None,
    })
}
