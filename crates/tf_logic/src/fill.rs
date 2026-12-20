//! Text with values: the parts of a `$"Score: {score}"` template, as C#'s
//! interpolated strings read it. `{{` and `}}` are a brace itself.

/// One part of a template.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Part {
    Text(String),
    /// A variable's name in braces.
    Name(String),
}

/// The parts of a template, or what C# would refuse about it.
pub fn parts(template: &str) -> Result<Vec<Part>, String> {
    let mut out = Vec::new();
    let mut text = String::new();
    let mut chars = template.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '{' if chars.peek() == Some(&'{') => {
                chars.next();
                text.push('{');
            }
            '}' if chars.peek() == Some(&'}') => {
                chars.next();
                text.push('}');
            }
            '{' => {
                let mut name = String::new();
                loop {
                    match chars.next() {
                        Some('}') => break,
                        Some(c) => name.push(c),
                        None => {
                            return Err(
                                "a { has no } after it. Write {name} for a value, or {{ for a { itself."
                                    .into(),
                            );
                        }
                    }
                }
                let name = name.trim().to_owned();
                if name.is_empty() {
                    return Err("there is a {} with no name in it.".into());
                }
                if !text.is_empty() {
                    out.push(Part::Text(std::mem::take(&mut text)));
                }
                out.push(Part::Name(name));
            }
            '}' => {
                return Err("a } has no { before it. Write }} for a } itself.".into());
            }
            c => text.push(c),
        }
    }
    if !text.is_empty() {
        out.push(Part::Text(text));
    }
    Ok(out)
}

/// The names in a template, in order, each once.
pub fn names(template: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for p in parts(template).unwrap_or_default() {
        if let Part::Name(n) = p
            && !out.contains(&n)
        {
            out.push(n);
        }
    }
    out
}

/// The template as C# writes it: braces doubled where they are text.
pub fn csharp_text(t: &str) -> String {
    t.replace('{', "{{").replace('}', "}}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_names_and_braces_as_csharp_does() {
        assert_eq!(
            parts("Score: {score} {{ok}}").unwrap(),
            vec![
                Part::Text("Score: ".into()),
                Part::Name("score".into()),
                Part::Text(" {ok}".into()),
            ]
        );
        assert!(parts("{score").is_err());
        assert!(parts("a } b").is_err());
        assert!(parts("{}").is_err());
        assert_eq!(names("{a} {b} {a}"), ["a", "b"]);
    }
}
