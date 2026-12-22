//! One grumble per report. It picks on the messages, never on the person.

use crate::report::Report;
use crate::rules::Issue;

pub fn line(report: &Report) -> String {
    let total = report.verdicts.len();
    let percent = |count: usize| count * 100 / total.max(1);
    let options: Vec<String> = match worst(report) {
        None => vec![
            "I looked for something to complain about. I am furious.".into(),
            "Clear, useful messages. What am I supposed to do all day?".into(),
            "Nothing to grumble about. This is the worst day of my life.".into(),
        ],
        Some(_) if report.score >= 90 => vec![
            "Annoyingly good. I had to squint to find a problem.".into(),
            "Fine. It's good. Don't make me say it twice.".into(),
        ],
        Some(Issue::Repeated) => {
            let (subject, count) = report.favourite().unwrap_or(("updates", 2));
            let subject: String = subject.chars().take(40).collect();
            vec![
                format!("\"{subject}\" appears {count} times. That's not a message, it's a chorus."),
                format!("{count} commits called \"{subject}\". Good luck finding the one that broke it."),
            ]
        }
        Some(Issue::Vague) => {
            let share = percent(report.count(Issue::Vague));
            vec![
                format!("{share}% of these say something changed. Thank you. So does the commit existing."),
                format!("{share}% of this history is a shrug in text form."),
            ]
        }
        Some(Issue::TooShort) => vec![
            format!(
                "{} messages under 10 characters. Were the keys on fire?",
                report.count(Issue::TooShort)
            ),
            "I've had longer conversations with a compiler error.".into(),
        ],
        Some(Issue::Unfinished) => vec![
            "So much work in progress. So little progress in work.".into(),
            "WIP is a note to yourself, not to history.".into(),
        ],
        Some(Issue::Empty) => {
            vec!["Some of these have no message at all. Bold. Unhelpful, but bold.".into()]
        }
        Some(Issue::TooLong) => vec!["Some of these first lines need a chapter index.".into()],
        Some(Issue::NoBlankLine | Issue::TrailingPeriod) => {
            vec!["The words are fine. The layout is why I drink coffee.".into()]
        }
    };
    // The same history always gets the same line, so output is repeatable.
    options[(total + report.score as usize) % options.len()].clone()
}

/// The issue that cost the most points overall.
fn worst(report: &Report) -> Option<Issue> {
    Issue::ALL
        .into_iter()
        .map(|issue| (issue, report.count(issue) as u32 * issue.penalty()))
        .filter(|(_, cost)| *cost > 0)
        .max_by_key(|(_, cost)| *cost)
        .map(|(issue, _)| issue)
}
