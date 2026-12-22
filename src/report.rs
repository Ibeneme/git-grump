//! Turns commits into a score, and the score into something to read.

use std::collections::{HashMap, HashSet};
use std::fmt::Write;

use crate::git::Commit;
use crate::roast;
use crate::rules::{self, Issue};

const WORST_SHOWN: usize = 5;

#[derive(Debug)]
pub struct Verdict {
    pub id: String,
    pub subject: String,
    pub issues: Vec<Issue>,
    pub score: u32,
}

#[derive(Debug)]
pub struct Report {
    /// Newest first.
    pub verdicts: Vec<Verdict>,
    pub score: u32,
}

impl Report {
    /// Expects commits from newest to oldest.
    pub fn new(commits: &[Commit]) -> Report {
        let mut seen = HashSet::new();
        // Oldest first, so the first use of a message is fine and later ones are not.
        let mut verdicts: Vec<Verdict> = commits
            .iter()
            .rev()
            .map(|commit| {
                let is_new = seen.insert(rules::normalise(&commit.message));
                let mut issues = rules::check(&commit.message);
                // "first commit" is a perfectly good name for the first commit.
                if commit.is_root {
                    issues.retain(|issue| *issue == Issue::Empty);
                } else if !is_new && !issues.contains(&Issue::Empty) {
                    issues.push(Issue::Repeated);
                }
                Verdict {
                    id: commit.id.clone(),
                    subject: rules::subject(&commit.message).to_string(),
                    score: rules::score(&issues),
                    issues,
                }
            })
            .collect();
        verdicts.reverse();

        let total: u64 = verdicts.iter().map(|v| u64::from(v.score)).sum();
        let score = match verdicts.len() as u64 {
            0 => 100,
            // Rounds down, so only a spotless history gets 100.
            count => (total / count) as u32,
        };
        Report { verdicts, score }
    }

    pub fn count(&self, issue: Issue) -> usize {
        self.verdicts
            .iter()
            .filter(|verdict| verdict.issues.contains(&issue))
            .count()
    }

    pub fn flagged(&self) -> usize {
        self.verdicts
            .iter()
            .filter(|v| !v.issues.is_empty())
            .count()
    }

    /// The most reused subject and how many times it appears.
    pub fn favourite(&self) -> Option<(&str, usize)> {
        let mut counts: HashMap<String, (&str, usize)> = HashMap::new();
        for verdict in self.verdicts.iter().filter(|v| !v.subject.is_empty()) {
            counts
                .entry(rules::normalise(&verdict.subject))
                .or_insert((&verdict.subject, 0))
                .1 += 1;
        }
        counts
            .into_values()
            .filter(|(_, count)| *count > 1)
            .max_by(|a, b| a.1.cmp(&b.1).then_with(|| b.0.cmp(a.0)))
    }

    pub fn text(&self, show_all: bool, polite: bool, colour: bool) -> String {
        let paint = Paint(colour);
        let mut out = String::new();
        let total = self.verdicts.len();
        if total == 0 {
            return "No commits to judge.\n".to_string();
        }

        let grade = rules::grade(self.score);
        let headline = format!("{}/100  grade {grade}", self.score);
        let _ = writeln!(
            out,
            "\n  {}   {total} {}, {} with problems",
            paint.score(self.score, &headline),
            if total == 1 { "commit" } else { "commits" },
            self.flagged()
        );
        if !polite {
            let _ = writeln!(out, "\n  \"{}\"", clean(&roast::line(self)));
        }

        if self.flagged() == 0 {
            out.push('\n');
            return out;
        }

        let _ = writeln!(out, "\n  {}", paint.bold("Problems"));
        for issue in Issue::ALL {
            let count = self.count(issue);
            if count > 0 {
                let _ = writeln!(out, "  {count:>6}  {:<16} {}", issue.id(), issue.advice());
            }
        }

        let mut worst: Vec<&Verdict> = self
            .verdicts
            .iter()
            .filter(|v| !v.issues.is_empty())
            .collect();
        worst.sort_by_key(|verdict| verdict.score);
        let title = if show_all {
            "Every problem commit"
        } else {
            "Worst commits"
        };
        let _ = writeln!(out, "\n  {}", paint.bold(title));
        let shown = if show_all { worst.len() } else { WORST_SHOWN };
        for verdict in worst.iter().take(shown) {
            let ids: Vec<&str> = verdict.issues.iter().map(|issue| issue.id()).collect();
            let _ = writeln!(
                out,
                "  {}  {}  {}",
                paint.dim(verdict.id.get(..8).unwrap_or(&verdict.id)),
                shorten(&verdict.subject, 50),
                paint.dim(&format!("({})", ids.join(", ")))
            );
        }
        if worst.len() > shown {
            let _ = writeln!(
                out,
                "  ...and {} more. Use --all to see them.",
                worst.len() - shown
            );
        }
        out.push('\n');
        out
    }

    pub fn json(&self) -> String {
        let mut out = String::new();
        let _ = write!(
            out,
            "{{\"score\":{},\"grade\":\"{}\",\"commits\":{},\"flagged\":{},\"issues\":{{",
            self.score,
            rules::grade(self.score),
            self.verdicts.len(),
            self.flagged()
        );
        for (index, issue) in Issue::ALL.into_iter().enumerate() {
            let comma = if index > 0 { "," } else { "" };
            let _ = write!(out, "{comma}\"{}\":{}", issue.id(), self.count(issue));
        }
        out.push_str("},\"problems\":[");
        for (index, verdict) in self
            .verdicts
            .iter()
            .filter(|v| !v.issues.is_empty())
            .enumerate()
        {
            let comma = if index > 0 { "," } else { "" };
            let ids: Vec<String> = verdict
                .issues
                .iter()
                .map(|i| format!("\"{}\"", i.id()))
                .collect();
            let _ = write!(
                out,
                "{comma}{{\"commit\":{},\"subject\":{},\"score\":{},\"issues\":[{}]}}",
                json_string(&verdict.id),
                json_string(&verdict.subject),
                verdict.score,
                ids.join(",")
            );
        }
        out.push_str("]}\n");
        out
    }
}

/// Commit messages are untrusted text: drop control characters and the
/// invisible ones that can reorder what a terminal shows.
pub fn clean(text: &str) -> String {
    text.chars()
        .filter(|c| {
            !c.is_control()
                && !matches!(*c as u32, 0x200B..=0x200F | 0x202A..=0x202E | 0x2060..=0x2069)
        })
        .collect()
}

fn shorten(text: &str, max: usize) -> String {
    let text = clean(text);
    if text.is_empty() {
        return "(empty)".to_string();
    }
    if text.chars().count() <= max {
        return text;
    }
    let kept: String = text.chars().take(max - 3).collect();
    format!("{}...", kept.trim_end())
}

fn json_string(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if c.is_control() => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

struct Paint(bool);

impl Paint {
    fn wrap(&self, code: &str, text: &str) -> String {
        if self.0 {
            format!("\x1b[{code}m{text}\x1b[0m")
        } else {
            text.to_string()
        }
    }
    fn bold(&self, text: &str) -> String {
        self.wrap("1", text)
    }
    fn dim(&self, text: &str) -> String {
        self.wrap("2", text)
    }
    fn score(&self, score: u32, text: &str) -> String {
        let code = match score {
            75.. => "1;32",
            60..=74 => "1;33",
            _ => "1;31",
        };
        self.wrap(code, text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Messages are given oldest first; the first one is the root commit.
    fn report(messages: &[&str]) -> Report {
        let mut commits: Vec<Commit> = messages
            .iter()
            .enumerate()
            .map(|(index, message)| Commit {
                id: format!("{index:040}"),
                is_root: index == 0,
                message: message.to_string(),
            })
            .collect();
        commits.reverse();
        Report::new(&commits)
    }

    #[test]
    fn a_clean_history_scores_100() {
        let report = report(&["init", "Add login page", "Add logout button"]);
        assert_eq!((report.score, report.flagged()), (100, 0));
    }

    #[test]
    fn only_later_repeats_are_flagged() {
        let report = report(&["init", "Add login page", "add login page", "Add login page"]);
        assert_eq!(report.count(Issue::Repeated), 2);
        assert!(report.verdicts[2].issues.is_empty());
        assert_eq!(report.favourite().map(|f| f.1), Some(3));
    }

    #[test]
    fn one_bad_commit_prevents_a_perfect_score() {
        let mut messages: Vec<String> = (0..500).map(|n| format!("Add page number {n}")).collect();
        messages.push("Add the last page.".into());
        let messages: Vec<&str> = messages.iter().map(String::as_str).collect();
        assert_eq!(report(&messages).score, 99);
    }

    #[test]
    fn an_empty_history_is_not_a_failure() {
        let report = Report::new(&[]);
        assert_eq!(report.score, 100);
        assert_eq!(report.text(false, false, false), "No commits to judge.\n");
    }

    #[test]
    fn terminal_codes_in_messages_are_removed() {
        let report = report(&["init", "fix\x1b[2J\u{202e}"]);
        let text = report.text(true, false, false);
        assert!(!text.contains('\x1b') && !text.contains('\u{202e}'));
    }

    #[test]
    fn json_is_escaped() {
        assert_eq!(json_string("a\"b\\c\td"), "\"a\\\"b\\\\c\\u0009d\"");
    }
}
