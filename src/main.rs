mod cli;
mod git;
mod report;
mod roast;
mod rules;

use std::io::{self, IsTerminal, Write};
use std::process::ExitCode;

use cli::{Action, Options, Source};
use report::Report;

const DEFAULT_MESSAGE_MINIMUM: u32 = 60;

fn main() -> ExitCode {
    let args = std::env::args_os()
        .skip(1)
        .map(|arg| arg.to_string_lossy().into_owned());
    let result = match cli::parse(args) {
        Ok(Action::Help) => print(cli::HELP).map(|()| true),
        Ok(Action::Version) => {
            print(concat!("git-grump ", env!("CARGO_PKG_VERSION"), "\n")).map(|()| true)
        }
        Ok(Action::Run(options)) => run(&options),
        Err(error) => Err(format!("{error}\nTry 'git grump -h' for help.")),
    };
    match result {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(1),
        Err(error) => {
            eprintln!("git-grump: {error}");
            ExitCode::from(2)
        }
    }
}

/// Returns whether the score met the minimum.
fn run(options: &Options) -> Result<bool, String> {
    match &options.source {
        Source::History(revision) => {
            let commits = git::log(&options.repo, revision.as_deref(), options.limit)?;
            let report = Report::new(&commits);
            if options.json {
                print(&report.json())?;
            } else {
                let colour = !options.no_color
                    && io::stdout().is_terminal()
                    && std::env::var_os("NO_COLOR").is_none_or(|value| value.is_empty());
                print(&report.text(options.show_all, options.polite, colour))?;
            }
            let minimum = options.min_score.unwrap_or(0);
            let passed = report.score >= minimum;
            if !passed {
                eprintln!(
                    "git-grump: score {} is below the minimum of {minimum}",
                    report.score
                );
            }
            Ok(passed)
        }
        Source::Message(message) => judge_message(message, options),
        Source::File(path) => {
            let bytes = std::fs::read(path)
                .map_err(|error| format!("could not read {}: {error}", path.display()))?;
            judge_message(&strip_comments(&String::from_utf8_lossy(&bytes)), options)
        }
    }
}

fn judge_message(message: &str, options: &Options) -> Result<bool, String> {
    let subject = rules::subject(message);
    // Git writes these itself, so a hook should not block them.
    let exempt = subject.starts_with("Merge ") || rules::is_autosquash(subject);
    let issues = if exempt {
        Vec::new()
    } else {
        rules::check(message)
    };
    let score = rules::score(&issues);
    let passed = score >= options.min_score.unwrap_or(DEFAULT_MESSAGE_MINIMUM);

    if options.json {
        let ids: Vec<String> = issues
            .iter()
            .map(|issue| format!("\"{}\"", issue.id()))
            .collect();
        print(&format!(
            "{{\"score\":{score},\"grade\":\"{}\",\"passed\":{passed},\"issues\":[{}]}}\n",
            rules::grade(score),
            ids.join(",")
        ))?;
    } else if !issues.is_empty() {
        let mut out = format!(
            "git-grump: {score}/100 for \"{}\"\n",
            report::clean(subject)
        );
        for issue in &issues {
            out.push_str(&format!("  - {}: {}\n", issue.id(), issue.advice()));
        }
        print(&out)?;
    } else {
        print("git-grump: 100/100. Fine.\n")?;
    }
    Ok(passed)
}

/// Removes what git adds to a commit message file: comments, and the diff
/// below the scissors line from `git commit --verbose`.
fn strip_comments(text: &str) -> String {
    text.lines()
        .take_while(|line| !(line.starts_with('#') && line.contains(">8")))
        .filter(|line| !line.starts_with('#'))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Like `print!`, but `git grump | head` ends quietly instead of crashing.
fn print(text: &str) -> Result<(), String> {
    let mut stdout = io::stdout().lock();
    match stdout
        .write_all(text.as_bytes())
        .and_then(|()| stdout.flush())
    {
        Err(error) if error.kind() != io::ErrorKind::BrokenPipe => {
            Err(format!("could not write output: {error}"))
        }
        _ => Ok(()),
    }
}
