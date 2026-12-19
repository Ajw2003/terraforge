//! Release notes: what changed in each version, for the people who use
//! TerraForge. Help > What's new shows them (help/mod.rs).
//!
//! - `release-notes/X.Y.Z.md` holds one version's notes. build.rs puts every
//!   one into the app, so What's new works with no internet.
//! - `release-notes/next/*.md` holds the lines for the next version, one
//!   small file per pull request so two never touch the same file.
//!   `cargo release-notes X.Y.Z "summary"` gathers them into `X.Y.Z.md`
//!   (src/bin/release-notes.rs).
//! - The Release workflow puts the same notes on the GitHub release, so an
//!   update that is ready shows them before it is installed.
//!
//! release-notes/README.md says how to write them.

/// `RELEASED_FILES`: (version, text) for every `release-notes/X.Y.Z.md`,
/// newest first. `NEXT_FILES`: (file name, text) for `release-notes/next/`.
mod files {
    include!(concat!(env!("OUT_DIR"), "/release_notes_files.rs"));
}

pub use files::{NEXT_FILES, RELEASED_FILES};

/// The sorts of change, in the order the notes list them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    New,
    Better,
    Fixed,
    GoodToKnow,
}

impl Kind {
    pub const ALL: [Kind; 4] = [Self::New, Self::Better, Self::Fixed, Self::GoodToKnow];

    /// The section heading in a notes file, and the word that starts a line
    /// in `next/` (followed by a colon).
    pub fn word(self) -> &'static str {
        match self {
            Self::New => "New",
            Self::Better => "Better",
            Self::Fixed => "Fixed",
            Self::GoodToKnow => "Good to know",
        }
    }

    #[allow(dead_code)] // Used by `gathering`.
    fn from_word(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.word() == word)
    }
}

/// One line of notes as it is shown.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Line {
    /// `# TerraForge 0.7.0`
    Title(String),
    /// `## New`
    Heading(String),
    /// `- ...` or `* ...`, with any lines that carry it on.
    Point(String),
    /// Any other paragraph.
    Text(String),
}

/// Notes in Markdown as lines to show: the notes files, and the notes
/// GitHub gives for a release that is ready to install. Only the plain
/// parts of Markdown are kept: bold, code marks and links become their words.
pub fn lines(text: &str) -> Vec<Line> {
    let mut out: Vec<Line> = Vec::new();
    // Whether the next line of words carries on the last one.
    let mut open = false;
    for raw in text.lines() {
        let line = raw.trim_end();
        let trimmed = line.trim_start();
        if trimmed.is_empty() {
            open = false;
            continue;
        }
        if let Some(t) = trimmed.strip_prefix("## ").or(trimmed.strip_prefix("### ")) {
            out.push(Line::Heading(plain(t)));
            open = false;
        } else if let Some(t) = trimmed.strip_prefix("# ") {
            out.push(Line::Title(plain(t)));
            open = false;
        } else if let Some(t) = trimmed.strip_prefix("- ").or(trimmed.strip_prefix("* ")) {
            out.push(Line::Point(plain(t)));
            open = true;
        } else if open {
            match out.last_mut() {
                Some(Line::Point(p) | Line::Text(p)) => {
                    p.push(' ');
                    p.push_str(&plain(trimmed));
                }
                _ => out.push(Line::Text(plain(trimmed))),
            }
        } else {
            out.push(Line::Text(plain(trimmed)));
            open = true;
        }
    }
    out
}

/// Markdown words without their marks: `**a**` and `` `a` `` become `a`,
/// `[a](https://...)` becomes `a`, and a bare address stays as it is.
pub fn plain(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find('[') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        match after.find("](").and_then(|close| {
            let target = &after[close + 2..];
            target.find(')').map(|end| (close, close + 2 + end + 1))
        }) {
            Some((close, skip)) => {
                out.push_str(&after[..close]);
                rest = &after[skip..];
            }
            None => {
                out.push('[');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out.replace("**", "").replace('`', "")
}

/// "0.7.0" as numbers, for putting versions in order. Anything that is not
/// three numbers comes out as `None`.
pub fn version_key(version: &str) -> Option<(u64, u64, u64)> {
    let mut parts = version.trim().trim_start_matches(['v', 'V']).split('.');
    let key = (
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
    );
    parts.next().is_none().then_some(key)
}

/// Whether version `a` comes after version `b`. Versions that can't be read
/// never do.
pub fn is_after(a: &str, b: &str) -> bool {
    matches!((version_key(a), version_key(b)), (Some(a), Some(b)) if a > b)
}

/// The notes of one version, if this build has them.
#[cfg(test)]
pub fn notes_for(version: &str) -> Option<&'static str> {
    RELEASED_FILES
        .iter()
        .find(|(v, _)| *v == version)
        .map(|(_, text)| *text)
}

/// What What's new should know when TerraForge opens.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AtStart {
    /// The value to keep in Settings: the newest version whose notes count
    /// as seen.
    pub seen: String,
    /// When TerraForge was updated since it last ran: the version it ran
    /// before, so What's new can mark every version after it as new.
    pub updated_from: Option<String>,
}

/// Works out [`AtStart`] from the last version whose notes were seen
/// (`stored`), whether there were saved settings at all (a first start has
/// none), this version, and the versions that have notes.
///
/// Settings saved before What's new existed have no `stored` version: that
/// copy was updated from the version before this one.
pub fn at_start(
    had_settings: bool,
    stored: Option<&str>,
    current: &str,
    released: &[&str],
) -> AtStart {
    let updated_from = match stored {
        Some(seen) if is_after(current, seen) => Some(seen.to_string()),
        Some(_) => None,
        None if had_settings => released
            .iter()
            .filter(|v| is_after(current, v))
            .max_by_key(|v| version_key(v))
            .map(|v| v.to_string()),
        None => None,
    };
    let seen = match stored {
        Some(seen) if !is_after(current, seen) => seen.to_string(),
        _ => current.to_string(),
    };
    AtStart { seen, updated_from }
}

/// Whether `version` came out after `updated_from` and is not newer than
/// this build: it is new since TerraForge last ran.
pub fn is_new_to_you(version: &str, updated_from: Option<&str>, current: &str) -> bool {
    updated_from.is_some_and(|from| is_after(version, from)) && !is_after(version, current)
}

// ---- Checking and gathering the files ---------------------------------------

/// The changes in one `release-notes/next/` file. The error names the line.
pub fn read_next_file(text: &str) -> Result<Vec<(Kind, String)>, String> {
    let mut out: Vec<(Kind, String)> = Vec::new();
    for (i, raw) in text.lines().enumerate() {
        let line = raw.trim_end();
        if line.is_empty() {
            continue;
        }
        if line.starts_with(' ') || line.starts_with('\t') {
            match out.last_mut() {
                Some((_, words)) => {
                    words.push(' ');
                    words.push_str(line.trim());
                    continue;
                }
                None => return Err(format!("line {}: starts with spaces", i + 1)),
            }
        }
        let change = line.strip_prefix("- ").and_then(|rest| {
            Kind::ALL.into_iter().find_map(|kind| {
                rest.strip_prefix(kind.word())
                    .and_then(|r| r.strip_prefix(':'))
                    .map(|words| (kind, words.trim().to_string()))
            })
        });
        match change {
            Some((_, words)) if words.is_empty() => {
                return Err(format!("line {}: says nothing after the colon", i + 1));
            }
            Some(change) => out.push(change),
            None => {
                return Err(format!(
                    "line {}: should start with \"- New:\", \"- Better:\", \"- Fixed:\" or \"- Good to know:\"",
                    i + 1
                ));
            }
        }
    }
    if out.is_empty() {
        return Err("it has no changes".into());
    }
    Ok(out)
}

/// Checking a version's file and gathering `next/` into one. Used by
/// src/bin/release-notes.rs and the tests, not by the editor.
#[allow(dead_code)]
pub mod gathering {
    use super::*;

    /// Checks a `release-notes/X.Y.Z.md` file against the layout in
    /// release-notes/README.md. The error names the line.
    pub fn check_version_file(version: &str, text: &str) -> Result<(), String> {
        let all: Vec<&str> = text.lines().collect();
        let line = |i: usize| all.get(i).copied().unwrap_or("");
        let title = format!("# TerraForge {version}");
        if line(0) != title {
            return Err(format!("line 1 should be \"{title}\""));
        }
        if !line(1).is_empty() || !line(2).starts_with("Released ") || !line(3).is_empty() {
            return Err(
                "line 3 should be \"Released\" and the date, with an empty line above and below"
                    .into(),
            );
        }
        let mut i = 4;
        let summary_start = i;
        while i < all.len() && !line(i).is_empty() {
            if line(i).starts_with('#') || line(i).starts_with("- ") {
                return Err(format!(
                    "line {}: one sentence about the version comes before the sections",
                    i + 1
                ));
            }
            i += 1;
        }
        if i == summary_start {
            return Err(
                "line 5 should be one sentence that says what this version is about".into(),
            );
        }
        let mut last: Option<Kind> = None;
        while i < all.len() {
            if line(i).is_empty() {
                i += 1;
                continue;
            }
            let Some(word) = line(i).strip_prefix("## ") else {
                return Err(format!(
                    "line {}: expected a section heading like \"## New\"",
                    i + 1
                ));
            };
            let Some(kind) = Kind::from_word(word) else {
                return Err(format!(
                    "line {}: the sections are New, Better, Fixed and Good to know",
                    i + 1
                ));
            };
            if last.is_some_and(|l| l >= kind) {
                return Err(format!(
                    "line {}: sections go in the order New, Better, Fixed, Good to know, once each",
                    i + 1
                ));
            }
            last = Some(kind);
            i += 1;
            let mut points = 0;
            while i < all.len() && !line(i).starts_with("## ") {
                let l = line(i);
                if let Some(point) = l.strip_prefix("- ") {
                    if point.trim().is_empty() {
                        return Err(format!("line {}: an empty point", i + 1));
                    }
                    points += 1;
                } else if l.starts_with("  ") && points > 0 {
                    // Carries on the point above.
                } else if !l.is_empty() {
                    return Err(format!(
                        "line {}: each change is a point starting with \"- \"",
                        i + 1
                    ));
                }
                i += 1;
            }
            if points == 0 {
                return Err(format!("the {word} section has no points"));
            }
        }
        if last.is_none() {
            return Err("there are no sections".into());
        }
        Ok(())
    }

    /// A version's notes file, made from the `next/` files (name, text) in
    /// name order. `date` is the day it is released, as (year, month, day).
    pub fn gather(
        version: &str,
        date: (i64, u32, u32),
        summary: &str,
        next_files: &[(String, String)],
    ) -> Result<String, String> {
        let summary = summary.trim();
        if summary.is_empty() {
            return Err("give one sentence that says what this version is about".into());
        }
        let mut changes: Vec<(Kind, String)> = Vec::new();
        for (name, text) in next_files {
            changes.extend(read_next_file(text).map_err(|e| format!("{name}: {e}"))?);
        }
        if changes.is_empty() {
            return Err("release-notes/next/ has no changes to gather".into());
        }
        let mut out = format!(
            "# TerraForge {version}\n\nReleased {}\n\n{summary}\n",
            date_words(date)
        );
        for kind in Kind::ALL {
            let points: Vec<&String> = changes
                .iter()
                .filter(|(k, _)| *k == kind)
                .map(|(_, w)| w)
                .collect();
            if points.is_empty() {
                continue;
            }
            out.push_str(&format!("\n## {}\n\n", kind.word()));
            for point in points {
                out.push_str(&format!("- {point}\n"));
            }
        }
        check_version_file(version, &out)?;
        Ok(out)
    }

    /// "20 December 2026".
    pub fn date_words((year, month, day): (i64, u32, u32)) -> String {
        const MONTHS: [&str; 12] = [
            "January",
            "February",
            "March",
            "April",
            "May",
            "June",
            "July",
            "August",
            "September",
            "October",
            "November",
            "December",
        ];
        let name = MONTHS[(month.clamp(1, 12) - 1) as usize];
        format!("{day} {name} {year}")
    }

    /// The calendar day `days` days after 1 January 1970.
    pub fn day_from_unix_days(days: i64) -> (i64, u32, u32) {
        // Howard Hinnant's days-to-civil.
        let z = days + 719_468;
        let era = z.div_euclid(146_097);
        let doe = z.rem_euclid(146_097);
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
        let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
        let year = yoe + era * 400 + i64::from(month <= 2);
        (year, month, day)
    }
}

#[cfg(test)]
mod tests {
    use super::gathering::*;
    use super::*;

    const CURRENT: &str = env!("CARGO_PKG_VERSION");

    #[test]
    fn this_version_has_notes() {
        assert!(
            notes_for(CURRENT).is_some(),
            "release-notes/{CURRENT}.md is missing. Gather the lines in release-notes/next/ with \
             `cargo release-notes {CURRENT} \"One sentence about this version.\"` \
             (release-notes/README.md)."
        );
    }

    #[test]
    fn every_notes_file_follows_the_layout() {
        assert!(!RELEASED_FILES.is_empty());
        for (version, text) in RELEASED_FILES {
            check_version_file(version, text)
                .unwrap_or_else(|e| panic!("release-notes/{version}.md: {e}"));
        }
    }

    #[test]
    fn notes_files_are_newest_first() {
        let keys: Vec<_> = RELEASED_FILES
            .iter()
            .map(|(v, _)| version_key(v).unwrap())
            .collect();
        assert!(keys.windows(2).all(|w| w[0] > w[1]), "{keys:?}");
    }

    #[test]
    fn every_next_file_can_be_gathered() {
        for (name, text) in NEXT_FILES {
            read_next_file(text).unwrap_or_else(|e| panic!("release-notes/next/{name}: {e}"));
        }
    }

    #[test]
    fn markdown_marks_are_taken_off() {
        assert_eq!(plain("**Bold** and `code`"), "Bold and code");
        assert_eq!(
            plain("See [the page](https://github.com/x) now"),
            "See the page now"
        );
        assert_eq!(plain("a [b] c"), "a [b] c");
        assert_eq!(plain("[Tweak] values"), "[Tweak] values");
    }

    #[test]
    fn lines_read_headings_points_and_carried_on_lines() {
        let text = "# TerraForge 1.0.0\n\nReleased 1 May 2027\n\n## New\n\n- One\n  carried on\n* Two\n\nWords\nmore words\n";
        assert_eq!(
            lines(text),
            vec![
                Line::Title("TerraForge 1.0.0".into()),
                Line::Text("Released 1 May 2027".into()),
                Line::Heading("New".into()),
                Line::Point("One carried on".into()),
                Line::Point("Two".into()),
                Line::Text("Words more words".into()),
            ]
        );
    }

    #[test]
    fn githubs_own_notes_show_as_points() {
        let text = "## What's Changed\r\n* Sky and weather by @Ajw2003 in https://github.com/Ajw2003/terraforge/pull/3\r\n";
        let got = lines(text);
        assert_eq!(got[0], Line::Heading("What's Changed".into()));
        assert!(matches!(&got[1], Line::Point(p) if p.starts_with("Sky and weather")));
    }

    #[test]
    fn versions_compare_as_numbers() {
        assert!(is_after("0.10.0", "0.9.0"));
        assert!(!is_after("0.7.0", "0.7.0"));
        assert!(!is_after("bad", "0.1.0"));
        assert_eq!(version_key("v1.2.3"), Some((1, 2, 3)));
        assert_eq!(version_key("1.2"), None);
    }

    #[test]
    fn a_first_start_has_nothing_new() {
        let start = at_start(false, None, "0.8.0", &["0.8.0", "0.7.0"]);
        assert_eq!(start.seen, "0.8.0");
        assert_eq!(start.updated_from, None);
    }

    #[test]
    fn an_update_marks_every_version_since_the_last_one_seen() {
        let start = at_start(true, Some("0.5.0"), "0.8.0", &[]);
        assert_eq!(start.seen, "0.8.0");
        assert_eq!(start.updated_from.as_deref(), Some("0.5.0"));
        let from = start.updated_from.as_deref();
        assert!(is_new_to_you("0.8.0", from, "0.8.0"));
        assert!(is_new_to_you("0.6.0", from, "0.8.0"));
        assert!(!is_new_to_you("0.5.0", from, "0.8.0"));
        assert!(!is_new_to_you("0.9.0", from, "0.8.0"));
    }

    #[test]
    fn the_same_version_again_has_nothing_new() {
        let start = at_start(true, Some("0.8.0"), "0.8.0", &[]);
        assert_eq!(start.updated_from, None);
        // Going back to an older version keeps the newer one as seen.
        let start = at_start(true, Some("0.9.0"), "0.8.0", &[]);
        assert_eq!(start.seen, "0.9.0");
        assert_eq!(start.updated_from, None);
    }

    #[test]
    fn settings_from_before_whats_new_count_as_the_version_before() {
        let start = at_start(true, None, "0.8.0", &["0.8.0", "0.7.0", "0.6.0"]);
        assert_eq!(start.updated_from.as_deref(), Some("0.7.0"));
    }

    #[test]
    fn next_files_read_each_kind_and_carried_on_lines() {
        let got =
            read_next_file("- New: A thing\n  that wraps\n- Good to know: Words\n\n- Fixed: X\n")
                .unwrap();
        assert_eq!(
            got,
            vec![
                (Kind::New, "A thing that wraps".into()),
                (Kind::GoodToKnow, "Words".into()),
                (Kind::Fixed, "X".into()),
            ]
        );
        assert!(read_next_file("- Added: old word\n").is_err());
        assert!(read_next_file("- New:\n").is_err());
        assert!(read_next_file("\n").is_err());
    }

    #[test]
    fn gathering_sorts_the_lines_into_sections() {
        let files = vec![
            (
                "a.md".to_string(),
                "- Fixed: Fix one\n- New: New one\n".to_string(),
            ),
            ("b.md".to_string(), "- New: New two\n".to_string()),
        ];
        let out = gather("1.0.0", (2027, 5, 1), "A good one.", &files).unwrap();
        assert_eq!(
            out,
            "# TerraForge 1.0.0\n\nReleased 1 May 2027\n\nA good one.\n\n## New\n\n- New one\n- New two\n\n## Fixed\n\n- Fix one\n"
        );
        assert!(gather("1.0.0", (2027, 5, 1), " ", &files).is_err());
        assert!(gather("1.0.0", (2027, 5, 1), "Words.", &[]).is_err());
    }

    #[test]
    fn badly_laid_out_files_say_which_line() {
        let good = "# TerraForge 1.0.0\n\nReleased 1 May 2027\n\nWords.\n\n## New\n\n- One\n";
        assert!(check_version_file("1.0.0", good).is_ok());
        assert!(check_version_file("1.0.1", good).is_err());
        let out_of_order = format!("{good}\n## Fixed\n\n- A\n\n## Better\n\n- B\n");
        assert!(
            check_version_file("1.0.0", &out_of_order)
                .unwrap_err()
                .contains("order")
        );
        let no_points = "# TerraForge 1.0.0\n\nReleased 1 May 2027\n\nWords.\n\n## New\n";
        assert!(check_version_file("1.0.0", no_points).is_err());
    }

    #[test]
    fn days_become_dates() {
        assert_eq!(day_from_unix_days(0), (1970, 1, 1));
        // 2026-12-19
        assert_eq!(day_from_unix_days(20_806), (2026, 12, 19));
        assert_eq!(date_words((2026, 12, 19)), "19 December 2026");
    }
}
