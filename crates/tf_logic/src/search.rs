//! Searching the Add a box list, with the Library's rule: a box shows when
//! every word typed is somewhere in its title, its C# words, its note,
//! where to use it, its group or its pins' types, in any order and any case.
//! So "list add", "+=", "float" and "timer" all find something.

use crate::vocab::{Group, Op};

/// Everything a search looks in for one box, lower case: its title, its
/// C# words, what it does, where to use it and its group. Not its pins'
/// types, or "float" would find every box with a number on it.
fn haystack(op: Op) -> String {
    let w = op.word();
    format!(
        "{} {} {} {} {}",
        w.title,
        w.csharp,
        w.help,
        op.use_when(),
        w.group.word()
    )
    .to_lowercase()
}

/// True when `op` fits what was typed. Nothing typed fits everything.
pub fn matches(op: Op, typed: &str) -> bool {
    let hay = haystack(op);
    typed
        .split_whitespace()
        .all(|word| hay.contains(&word.to_lowercase()))
}

/// The boxes that fit, by group, in list order: only groups with a match.
pub fn found(typed: &str) -> Vec<(Group, Vec<Op>)> {
    Group::ALL
        .iter()
        .filter_map(|g| {
            let ops: Vec<Op> = Op::ALL
                .iter()
                .copied()
                .filter(|o| o.word().group == *g && matches(*o, typed))
                .collect();
            (!ops.is_empty()).then_some((*g, ops))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn titles(typed: &str) -> Vec<&'static str> {
        found(typed)
            .into_iter()
            .flat_map(|(_, ops)| ops)
            .map(|o| o.word().title)
            .collect()
    }

    #[test]
    fn every_word_must_match_in_any_order() {
        assert!(titles("variable local").contains(&"Local variable"));
        assert!(titles("local variable").contains(&"Local variable"));
        assert!(!titles("local timer").contains(&"Local variable"));
    }

    #[test]
    fn csharp_words_find_boxes() {
        assert!(titles("+=").contains(&"Change variable"));
        assert!(titles("%").contains(&"Remainder"));
        assert!(titles("int.Parse").contains(&"Read an int from text"));
        let f = titles("float");
        assert!(f.contains(&"float"));
        assert!(f.contains(&"To float"));
        // The boxes that say they work on floats, not every box with a
        // float pin.
        assert!(f.len() < Op::ALL.len() / 4, "{} boxes: {f:?}", f.len());
    }

    #[test]
    fn nothing_typed_shows_every_box_once() {
        let all: usize = found("").iter().map(|(_, ops)| ops.len()).sum();
        assert_eq!(all, Op::ALL.len());
        assert!(found("zzzz nothing like this").is_empty());
    }
}
