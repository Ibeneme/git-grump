//! The rules that decide whether a commit message is any good.

use std::collections::HashSet;

const MIN_SUBJECT: usize = 10;
const MAX_SUBJECT: usize = 72;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Issue {
    Empty,
    Vague,
    Unfinished,
    TooShort,
    Repeated,
    TooLong,
    NoBlankLine,
    TrailingPeriod,
}

impl Issue {
    pub const ALL: [Issue; 8] = [
        Issue::Empty,
        Issue::Vague,
        Issue::Unfinished,
        Issue::TooShort,
        Issue::Repeated,
        Issue::TooLong,
        Issue::NoBlankLine,
        Issue::TrailingPeriod,
    ];

    /// Points taken off a commit's 100.
    pub fn penalty(self) -> u32 {
        match self {
            Issue::Empty => 100,
            Issue::Vague => 70,
            Issue::Unfinished => 50,
            Issue::TooShort => 40,
            Issue::Repeated => 40,
            Issue::TooLong => 15,
            Issue::NoBlankLine => 10,
            Issue::TrailingPeriod => 5,
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Issue::Empty => "empty",
            Issue::Vague => "vague",
            Issue::Unfinished => "unfinished",
            Issue::TooShort => "too-short",
            Issue::Repeated => "repeated",
            Issue::TooLong => "too-long",
            Issue::NoBlankLine => "no-blank-line",
            Issue::TrailingPeriod => "trailing-period",
        }
    }

    pub fn advice(self) -> &'static str {
        match self {
            Issue::Empty => "write a message",
            Issue::Vague => "say what changed, not just that something did",
            Issue::Unfinished => "squash WIP and fixup commits before sharing them",
            Issue::TooShort => "use at least 10 characters",
            Issue::Repeated => "an earlier commit already has this message",
            Issue::TooLong => "keep the first line within 72 characters",
            Issue::NoBlankLine => "leave a blank line after the first line",
            Issue::TrailingPeriod => "drop the full stop at the end of the first line",
        }
    }
}

/// Words that say nothing on their own. A subject made only of these is vague.
const FILLER: &[&str] = &[
    "a",
    "again",
    "all",
    "and",
    "another",
    "bug",
    "bugs",
    "bugfix",
    "change",
    "changed",
    "changes",
    "clean",
    "cleaned",
    "cleaning",
    "cleanup",
    "code",
    "commit",
    "done",
    "edit",
    "edits",
    "few",
    "file",
    "files",
    "final",
    "fix",
    "fixed",
    "fixes",
    "fixing",
    "hotfix",
    "improvement",
    "improvements",
    "issue",
    "issues",
    "it",
    "latest",
    "minor",
    "misc",
    "more",
    "my",
    "new",
    "now",
    "ok",
    "other",
    "patch",
    "please",
    "push",
    "quick",
    "refactor",
    "refactoring",
    "save",
    "small",
    "some",
    "stuff",
    "temp",
    "test",
    "testing",
    "the",
    "things",
    "this",
    "tmp",
    "tweak",
    "tweaks",
    "up",
    "update",
    "updated",
    "updates",
    "updating",
    "various",
    "work",
    "working",
];

pub fn subject(message: &str) -> &str {
    message.trim_start().lines().next().unwrap_or("").trim()
}

/// Lower-cased subject, used to spot repeats.
pub fn normalise(message: &str) -> String {
    subject(message)
        .to_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Checks everything that can be judged from one message alone.
pub fn check(message: &str) -> Vec<Issue> {
    let subject = subject(message);
    if subject.is_empty() {
        return vec![Issue::Empty];
    }

    let mut issues = Vec::new();
    if is_unfinished(subject) {
        issues.push(Issue::Unfinished);
    } else if is_vague(subject) {
        issues.push(Issue::Vague);
    }
    let width = display_width(subject);
    if width < MIN_SUBJECT && !is_version(subject) {
        issues.push(Issue::TooShort);
    }
    if width > MAX_SUBJECT {
        issues.push(Issue::TooLong);
    }
    if message
        .trim_start()
        .lines()
        .nth(1)
        .is_some_and(|line| !line.trim().is_empty())
    {
        issues.push(Issue::NoBlankLine);
    }
    if subject.ends_with('.') && !subject.ends_with("..") {
        issues.push(Issue::TrailingPeriod);
    }
    issues
}

pub fn score(issues: &[Issue]) -> u32 {
    100u32.saturating_sub(issues.iter().map(|i| i.penalty()).sum())
}

pub fn grade(score: u32) -> char {
    match score {
        90.. => 'A',
        75..=89 => 'B',
        60..=74 => 'C',
        40..=59 => 'D',
        _ => 'F',
    }
}

/// `fixup!`, `squash!` and `amend!` commits, which git itself creates.
pub fn is_autosquash(subject: &str) -> bool {
    ["fixup!", "squash!", "amend!"]
        .iter()
        .any(|prefix| subject.starts_with(prefix))
}

fn is_unfinished(subject: &str) -> bool {
    let first_word = subject
        .split(|c: char| !c.is_alphanumeric())
        .find(|word| !word.is_empty());
    is_autosquash(subject) || first_word.is_some_and(|word| word.eq_ignore_ascii_case("wip"))
}

fn is_vague(subject: &str) -> bool {
    if is_version(subject) {
        return false;
    }
    let text = strip_conventional_prefix(subject).to_lowercase();
    let filler: HashSet<&str> = FILLER.iter().copied().collect();
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .all(|word| filler.contains(word))
}

/// Turns `fix(api)!: handle timeouts` into `handle timeouts`.
fn strip_conventional_prefix(subject: &str) -> &str {
    let Some((prefix, rest)) = subject.split_once(':') else {
        return subject;
    };
    let kind = prefix.split(['(', '!']).next().unwrap_or("");
    if !kind.is_empty() && kind.chars().all(|c| c.is_ascii_alphabetic()) {
        rest.trim()
    } else {
        subject
    }
}

/// `v1.2.3`, `1.0` or `2.0.0-rc.1`: short, but clear.
fn is_version(subject: &str) -> bool {
    let text = subject.strip_prefix(['v', 'V']).unwrap_or(subject);
    let core = text.split(['-', '+']).next().unwrap_or("");
    !text.contains(char::is_whitespace)
        && core.contains('.')
        && core
            .split('.')
            .all(|part| !part.is_empty() && part.chars().all(|c| c.is_ascii_digit()))
}

/// Chinese, Japanese and Korean characters carry more meaning each, so they
/// count double, the same as they do on screen.
fn display_width(text: &str) -> usize {
    text.chars()
        .map(|c| match c as u32 {
            0x1100..=0x115F | 0x2E80..=0xA4CF | 0xAC00..=0xD7A3 | 0xF900..=0xFAFF => 2,
            0xFE30..=0xFE4F | 0xFF00..=0xFF60 | 0x20000..=0x3FFFD => 2,
            _ => 1,
        })
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn good_messages_pass() {
        for message in [
            "Add login page",
            "fix(api): handle expired tokens",
            "Update README.md",
            "Fix crash when the cart is empty\n\nThe total was read before it loaded.",
            "v1.2.3",
            "2.0.0-rc.1",
            "修复登录错误",
        ] {
            assert_eq!(check(message), vec![], "{message}");
        }
    }

    #[test]
    fn filler_is_vague() {
        for message in [
            "various updates",
            "fix: more fixes",
            "Minor changes!!!",
            "............",
        ] {
            assert!(check(message).contains(&Issue::Vague), "{message}");
        }
        assert_eq!(check("updates"), vec![Issue::Vague, Issue::TooShort]);
    }

    #[test]
    fn unfinished_work_is_flagged_once() {
        assert_eq!(check("WIP: checkout flow"), vec![Issue::Unfinished]);
        assert_eq!(check("fixup! Add login page"), vec![Issue::Unfinished]);
        assert_eq!(check("[wip] checkout flow"), vec![Issue::Unfinished]);
        assert_eq!(check("Wipe the cache on logout"), vec![]);
    }

    #[test]
    fn length_limits_are_exact() {
        assert!(check("Add logos").contains(&Issue::TooShort));
        assert!(!check("Add logos2").contains(&Issue::TooShort));
        assert!(!check(&format!("Add {}", "x".repeat(68))).contains(&Issue::TooLong));
        assert!(check(&format!("Add {}", "x".repeat(69))).contains(&Issue::TooLong));
    }

    #[test]
    fn layout_is_checked() {
        assert_eq!(check("Add login page."), vec![Issue::TrailingPeriod]);
        assert_eq!(check("Add login page..."), vec![]);
        assert_eq!(
            check("Add login page\nwith tests"),
            vec![Issue::NoBlankLine]
        );
        assert_eq!(check("  \n \n"), vec![Issue::Empty]);
        assert_eq!(check(""), vec![Issue::Empty]);
    }

    #[test]
    fn scores_never_go_below_zero() {
        assert_eq!(score(&[]), 100);
        assert_eq!(score(&[Issue::Vague, Issue::TooShort, Issue::Repeated]), 0);
        assert_eq!(grade(100), 'A');
        assert_eq!(grade(89), 'B');
        assert_eq!(grade(0), 'F');
    }

    #[test]
    fn repeats_ignore_case_and_spacing() {
        assert_eq!(normalise("Fix  Login\n\nbody"), normalise("fix login"));
    }
}
