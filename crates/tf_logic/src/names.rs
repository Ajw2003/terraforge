//! C# names for fields and local variables: what C# allows, turning a
//! name typed in plain words into one, and matching names the way screens
//! do.

/// C#'s reserved words, which can't be a variable's name.
pub const KEYWORDS: &[&str] = &[
    "abstract",
    "as",
    "base",
    "bool",
    "break",
    "byte",
    "case",
    "catch",
    "char",
    "checked",
    "class",
    "const",
    "continue",
    "decimal",
    "default",
    "delegate",
    "do",
    "double",
    "else",
    "enum",
    "event",
    "explicit",
    "extern",
    "false",
    "finally",
    "fixed",
    "float",
    "for",
    "foreach",
    "goto",
    "if",
    "implicit",
    "in",
    "int",
    "interface",
    "internal",
    "is",
    "lock",
    "long",
    "namespace",
    "new",
    "null",
    "object",
    "operator",
    "out",
    "override",
    "params",
    "private",
    "protected",
    "public",
    "readonly",
    "ref",
    "return",
    "sbyte",
    "sealed",
    "short",
    "sizeof",
    "stackalloc",
    "static",
    "string",
    "struct",
    "switch",
    "this",
    "throw",
    "true",
    "try",
    "typeof",
    "uint",
    "ulong",
    "unchecked",
    "unsafe",
    "ushort",
    "using",
    "virtual",
    "void",
    "volatile",
    "while",
];

/// Names the C# behaviour already uses, which a field or local would hide.
pub const TAKEN: &[&str] = &["Me", "Player", "Position", "Vars", "SecondsPlayed"];

/// A name C# accepts for a variable: letters, digits and `_`, not starting
/// with a digit, and not one of C#'s words.
pub fn is_csharp_name(name: &str) -> bool {
    let mut cs = name.chars();
    let Some(first) = cs.next() else {
        return false;
    };
    (first.is_ascii_alphabetic() || first == '_')
        && cs.all(|c| c.is_ascii_alphanumeric() || c == '_')
        && !KEYWORDS.contains(&name)
}

/// Why `name` can't be a C# variable name, in plain words, or None when it can.
pub fn name_problem(name: &str) -> Option<String> {
    let name = name.trim();
    if name.is_empty() {
        return Some("A variable needs a name.".into());
    }
    if KEYWORDS.contains(&name) {
        return Some(format!(
            "{name} is one of C#'s own words, so it can't be a variable's name. Try my{}.",
            capitalise(name)
        ));
    }
    if TAKEN.contains(&name) {
        return Some(format!(
            "{name} is already a name every behaviour has, so it can't be a variable's name too."
        ));
    }
    if !is_csharp_name(name) {
        return Some(format!(
            "{name} can't be a C# name: use letters, digits and _, starting with a letter. {} would work.",
            csharp_name(name)
        ));
    }
    None
}

fn capitalise(s: &str) -> String {
    let mut cs = s.chars();
    match cs.next() {
        Some(c) => c.to_ascii_uppercase().to_string() + cs.as_str(),
        None => String::new(),
    }
}

/// A C# name made from words: "high score" becomes `highScore`, "2 lives"
/// becomes `_2Lives`. A name that already works stays as it is.
pub fn csharp_name(text: &str) -> String {
    let text = text.trim();
    if is_csharp_name(text) {
        return text.to_owned();
    }
    let mut out = String::new();
    for (i, word) in text
        .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .filter(|w| !w.is_empty())
        .enumerate()
    {
        if i == 0 {
            out.push_str(word);
        } else {
            out.push_str(&capitalise(word));
        }
    }
    if out.is_empty() {
        out = "value".into();
    }
    if out.starts_with(|c: char| c.is_ascii_digit()) {
        out.insert(0, '_');
    }
    if KEYWORDS.contains(&out.as_str()) || TAKEN.contains(&out.as_str()) {
        out = format!("my{}", capitalise(&out));
    }
    out
}

/// Two names mean the same variable to a screen: the same letters and
/// digits, ignoring case, spaces and punctuation. So a HUD showing
/// "high score" finds the field `highScore`.
pub fn same_name(a: &str, b: &str) -> bool {
    let (a, b) = (key(a), key(b));
    !a.is_empty() && a == b
}

/// A name with only its letters and digits, lower case: what
/// [`same_name`] compares.
pub fn key(name: &str) -> String {
    name.chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

/// The name with its first letter small: `Bonus` becomes `bonus`.
pub fn lower_first(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_lowercase().chain(c).collect(),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_follow_csharp() {
        assert!(is_csharp_name("score"));
        assert!(is_csharp_name("_hidden2"));
        assert!(!is_csharp_name("2fast"));
        assert!(!is_csharp_name("high score"));
        assert!(!is_csharp_name("int"));
        assert!(!is_csharp_name(""));
        assert_eq!(csharp_name("high score"), "highScore");
        assert_eq!(csharp_name("Score"), "Score");
        assert_eq!(csharp_name("2 lives"), "_2Lives");
        assert_eq!(csharp_name("int"), "myInt");
        assert_eq!(csharp_name("???"), "value");
        assert!(name_problem("score").is_none());
        assert!(name_problem("float").is_some());
        assert!(name_problem("Me").is_some());
    }

    #[test]
    fn screens_match_names_loosely() {
        assert!(same_name("high score", "highScore"));
        assert!(same_name("Score", "score"));
        assert!(!same_name("score", "scores"));
        assert!(!same_name("", ""));
    }
}
