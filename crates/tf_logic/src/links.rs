//! Boxes that point at something in the scene: a screen from Menus and
//! HUD, a button on one of them, or a Library object or model. You pick it
//! from a list in the box's settings, and the box keeps the thing's fixed
//! key in [`LogicNode::link`]. The box's `name` follows the thing's name,
//! so renaming the screen, button or object never breaks the box. Play
//! mode, Show as C# and the exports read `name`, as they always have.
//!
//! This crate doesn't know the scene's screens or objects: the app hands
//! them over as [`Targets`].

use crate::check::Issue;
use crate::node::{Behaviour, Behaviours, LogicNode};
use crate::vocab::Op;

/// What kind of thing a box points at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A screen from Menus and HUD.
    Screen,
    /// A button on one of the screens.
    Button,
    /// A Library object or model: every copy of it in the scene.
    Object,
}

impl Kind {
    /// What a box with this op points at, if it points at something.
    pub fn of(op: Op) -> Option<Self> {
        Some(match op {
            Op::ShowScreen | Op::HideScreen => Self::Screen,
            Op::ButtonPressed => Self::Button,
            Op::EveryCopyOf | Op::FindByName => Self::Object,
            _ => return None,
        })
    }

    /// The thing's word in plain text: "screen".
    pub fn word(self) -> &'static str {
        match self {
            Self::Screen => "screen",
            Self::Button => "button",
            Self::Object => "object",
        }
    }

    /// The word with "a" or "an": "an object".
    pub fn a(self) -> &'static str {
        match self {
            Self::Screen => "a screen",
            Self::Button => "a button",
            Self::Object => "an object",
        }
    }

    /// Where to make one, for a box that has none to pick.
    pub fn where_made(self) -> &'static str {
        match self {
            Self::Screen => "Make one in Menus and HUD.",
            Self::Button => "Add a button to a screen in Menus and HUD.",
            Self::Object => "Place a Library object or make a model first.",
        }
    }
}

/// One thing a box can point at.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Target {
    /// Fixed for the thing's life: `screen:3`, `button:12`, a Library
    /// object's key such as `builtin:boulder`, or `model:2`.
    pub key: String,
    /// Its name now, as the box and C# write it.
    pub name: String,
    /// Where it is, to tell apart things with the same name in the list:
    /// a button's screen. Empty when there is nothing to add.
    pub place: String,
}

impl Target {
    pub fn new(key: impl Into<String>, name: impl Into<String>, place: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            name: name.into(),
            place: place.into(),
        }
    }

    /// How the list shows it: "Play (on Main menu)".
    pub fn label(&self) -> String {
        if self.place.is_empty() {
            self.name.trim().to_owned()
        } else {
            format!("{} (on {})", self.name.trim(), self.place)
        }
    }
}

/// Every thing in the scene a box can point at, from the app.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Targets {
    pub screens: Vec<Target>,
    pub buttons: Vec<Target>,
    pub objects: Vec<Target>,
}

/// The key a screen is linked by.
pub fn screen_key(id: u64) -> String {
    format!("screen:{id}")
}

/// The key a button is linked by: its element id in Menus and HUD.
pub fn button_key(id: u64) -> String {
    format!("button:{id}")
}

fn same(a: &str, b: &str) -> bool {
    a.trim().eq_ignore_ascii_case(b.trim())
}

impl Targets {
    pub fn of(&self, kind: Kind) -> &[Target] {
        match kind {
            Kind::Screen => &self.screens,
            Kind::Button => &self.buttons,
            Kind::Object => &self.objects,
        }
    }

    /// The thing with this key.
    pub fn get(&self, kind: Kind, key: &str) -> Option<&Target> {
        self.of(kind).iter().find(|t| t.key == key)
    }

    /// The first thing with this name, as Play mode finds it (case and
    /// spaces at the ends don't matter).
    pub fn named(&self, kind: Kind, name: &str) -> Option<&Target> {
        self.of(kind).iter().find(|t| same(&t.name, name))
    }
}

/// Keep one box pointing at its thing: a linked box takes its thing's
/// name now; a box whose thing was deleted lets go of it and keeps the
/// name (Things to fix shows it, and it links again if a thing with that
/// name comes back, as undo brings it); a box not linked yet links to the
/// thing with its name, and takes its spelling. True when the box changed.
pub fn follow_node(n: &mut LogicNode, targets: &Targets) -> bool {
    let Some(kind) = Kind::of(n.op) else {
        return false;
    };
    if !n.link.is_empty() {
        return match targets.get(kind, &n.link) {
            Some(t) if t.name != n.name => {
                n.name = t.name.clone();
                true
            }
            Some(_) => false,
            None => {
                n.link.clear();
                true
            }
        };
    }
    if n.name.trim().is_empty() {
        return false;
    }
    match targets.named(kind, &n.name) {
        Some(t) => {
            pick(n, t);
            true
        }
        None => false,
    }
}

/// [`follow_node`] for every box of every behaviour. True when anything
/// changed.
pub fn follow(all: &mut Behaviours, targets: &Targets) -> bool {
    let mut changed = false;
    for b in all.values_mut().flatten() {
        if b.script.is_some() {
            continue;
        }
        for n in b.graph.nodes_mut() {
            changed |= follow_node(&mut n.kind, targets);
        }
    }
    changed
}

/// Point a box at `target`, as picking it from the list does.
pub fn pick(n: &mut LogicNode, target: &Target) {
    n.link = target.key.clone();
    n.name = target.name.clone();
}

/// Boxes that point at nothing: no screen, button or object picked, or a
/// name that nothing in the scene has. Play mode would quietly do nothing
/// for them, so they show in Things to fix.
pub fn issues(b: &Behaviour, targets: &Targets) -> Vec<Issue> {
    let mut out = Vec::new();
    for n in b.graph.nodes() {
        let Some(kind) = Kind::of(n.kind.op) else {
            continue;
        };
        let title = n.kind.op.word().title;
        let name = n.kind.name.trim();
        let found = if n.kind.link.is_empty() {
            targets.named(kind, name).is_some()
        } else {
            targets.get(kind, &n.kind.link).is_some()
        };
        // Find by name can also name one thing, like Coin 12, that no list
        // knows before play.
        if found || (n.kind.op == Op::FindByName && !name.is_empty()) {
            continue;
        }
        let word = kind.word();
        let message = if targets.of(kind).is_empty() {
            format!(
                "{title} has no {word} to point at yet. {}",
                kind.where_made()
            )
        } else if name.is_empty() {
            format!(
                "Pick {} for this {title} box from the list in its settings.",
                kind.a()
            )
        } else {
            format!(
                "{title}: there is no {word} called {name}. Pick one from the list in the box's settings."
            )
        };
        out.push(Issue {
            node: Some(n.id),
            message,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn targets() -> Targets {
        Targets {
            screens: vec![
                Target::new(screen_key(1), "You win", ""),
                Target::new(screen_key(2), "You lose", ""),
            ],
            buttons: vec![
                Target::new(button_key(10), "Play", "Main menu"),
                Target::new(button_key(11), "Play", "Pause"),
            ],
            objects: vec![Target::new("builtin:coin", "Coin", "")],
        }
    }

    fn named(op: Op, name: &str) -> LogicNode {
        LogicNode {
            name: name.into(),
            ..LogicNode::new(op)
        }
    }

    #[test]
    fn an_old_box_links_by_its_name_and_then_follows_a_rename() {
        let mut t = targets();
        // A box saved before links: only the name, in other case.
        let mut n = named(Op::ShowScreen, " you WIN ");
        assert!(follow_node(&mut n, &t));
        assert_eq!(n.link, "screen:1");
        assert_eq!(n.name, "You win");
        t.screens[0].name = "Victory".into();
        assert!(follow_node(&mut n, &t));
        assert_eq!(n.name, "Victory");
        assert!(!follow_node(&mut n, &t), "nothing more to do");
    }

    #[test]
    fn a_deleted_screen_lets_go_and_links_again_when_it_comes_back() {
        let mut t = targets();
        let mut n = named(Op::HideScreen, "You lose");
        follow_node(&mut n, &t);
        let gone = t.screens.remove(1);
        assert!(follow_node(&mut n, &t));
        assert!(n.link.is_empty());
        assert_eq!(n.name, "You lose", "keeps the name to show what is missing");
        t.screens.push(gone);
        follow_node(&mut n, &t);
        assert_eq!(n.link, "screen:2");
    }

    #[test]
    fn picking_sets_the_link_and_the_name() {
        let t = targets();
        let mut n = LogicNode::new(Op::ButtonPressed);
        pick(&mut n, &t.buttons[1]);
        assert_eq!((n.link.as_str(), n.name.as_str()), ("button:11", "Play"));
        // The second Play button stays picked, not the first with its name.
        assert!(!follow_node(&mut n, &t));
        assert_eq!(n.link, "button:11");
    }

    #[test]
    fn boxes_that_point_at_nothing_show_in_things_to_fix() {
        let t = targets();
        let mut b = Behaviour::new("Rules");
        b.graph.add(named(Op::ShowScreen, "You win"), [0.0, 0.0]);
        b.graph.add(named(Op::ShowScreen, "You wim"), [0.0, 0.0]);
        b.graph.add(named(Op::EveryCopyOf, ""), [0.0, 0.0]);
        b.graph.add(named(Op::FindByName, "Coin 12"), [0.0, 0.0]);
        let m: Vec<String> = issues(&b, &t).into_iter().map(|i| i.message).collect();
        assert_eq!(m.len(), 2, "{m:?}");
        assert!(m[0].contains("no screen called You wim"), "{m:?}");
        assert!(
            m[1].starts_with("Pick an object for this Every copy of box"),
            "{m:?}"
        );
        let none = issues(&b, &Targets::default());
        assert!(
            none[0].message.contains("Make one in Menus and HUD"),
            "{none:?}"
        );
    }

    #[test]
    fn a_links_key_is_saved_and_an_unlinked_box_saves_no_link() {
        let mut n = named(Op::ShowScreen, "You win");
        let plain = serde_json::to_string(&n).unwrap();
        assert!(!plain.contains("link"), "{plain}");
        n.link = screen_key(1);
        let back: LogicNode = serde_json::from_str(&serde_json::to_string(&n).unwrap()).unwrap();
        assert_eq!(back.link, "screen:1");
    }
}
