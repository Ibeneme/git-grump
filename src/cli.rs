//! Command-line options.

use std::path::PathBuf;

pub const HELP: &str = "\
git-grump: grades your git commit messages, and grumbles about the bad ones.

USAGE:
    git grump [OPTIONS] [REVISION]
    git grump --message <TEXT>
    git grump --file <PATH>

ARGS:
    [REVISION]            Branch, tag or range to grade, such as main..HEAD [default: HEAD]

OPTIONS:
    -C, --repo <PATH>     Repository to grade [default: current folder]
    -n, --limit <N>       Only grade the newest N commits
    -a, --all             List every problem commit, not just the worst five
    -m, --min-score <N>   Exit with code 1 if the score is below N
        --message <TEXT>  Grade one message instead of a repository
        --file <PATH>     Grade a message file, for use in a commit-msg hook
        --json            Print the result as JSON
        --polite          Skip the grumbling
        --no-color        Turn off colours
    -h, --help            Show this help
    -V, --version         Show the version

EXIT CODES:
    0  fine    1  score below the minimum    2  something went wrong

With --message and --file the minimum score is 60 unless you set one.
";

#[derive(Debug, PartialEq, Eq)]
pub enum Source {
    History(Option<String>),
    Message(String),
    File(PathBuf),
}

#[derive(Debug, PartialEq, Eq)]
pub struct Options {
    pub repo: PathBuf,
    pub source: Source,
    pub limit: Option<usize>,
    pub min_score: Option<u32>,
    pub show_all: bool,
    pub json: bool,
    pub polite: bool,
    pub no_color: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Action {
    Run(Options),
    Help,
    Version,
}

pub fn parse(args: impl IntoIterator<Item = String>) -> Result<Action, String> {
    let mut options = Options {
        repo: PathBuf::from("."),
        source: Source::History(None),
        limit: None,
        min_score: None,
        show_all: false,
        json: false,
        polite: false,
        no_color: false,
    };
    let mut source: Option<Source> = None;
    let mut set_source = |new: Source| match source.replace(new) {
        None => Ok(()),
        Some(_) => Err("give only one of REVISION, --message or --file".to_string()),
    };

    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        let (name, inline) = match arg.split_once('=') {
            Some((name, value)) if name.starts_with("--") => {
                (name.to_string(), Some(value.to_string()))
            }
            _ => (arg, None),
        };
        let has_inline = inline.is_some();
        let mut value = || {
            inline
                .clone()
                .or_else(|| args.next())
                .ok_or_else(|| format!("{name} needs a value"))
        };
        let takes_value = match name.as_str() {
            "-C" | "--repo" => {
                options.repo = PathBuf::from(value()?);
                true
            }
            "-n" | "--limit" => {
                let text = value()?;
                options.limit = Some(
                    text.parse()
                        .map_err(|_| format!("--limit needs a whole number, not '{text}'"))?,
                );
                true
            }
            "-m" | "--min-score" => {
                let text = value()?;
                let score = text.parse().ok().filter(|score| *score <= 100);
                options.min_score =
                    Some(score.ok_or_else(|| format!("--min-score needs 0 to 100, not '{text}'"))?);
                true
            }
            "--message" => {
                set_source(Source::Message(value()?))?;
                true
            }
            "--file" => {
                set_source(Source::File(PathBuf::from(value()?)))?;
                true
            }
            "-a" | "--all" => {
                options.show_all = true;
                false
            }
            "--json" => {
                options.json = true;
                false
            }
            "--polite" => {
                options.polite = true;
                false
            }
            "--no-color" => {
                options.no_color = true;
                false
            }
            "-h" | "--help" => return Ok(Action::Help),
            "-V" | "--version" => return Ok(Action::Version),
            other if other.starts_with('-') => return Err(format!("unknown option '{other}'")),
            revision => {
                set_source(Source::History(Some(revision.to_string())))?;
                false
            }
        };
        if has_inline && !takes_value {
            return Err(format!("{name} does not take a value"));
        }
    }
    if let Some(source) = source {
        options.source = source;
    }
    Ok(Action::Run(options))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(args: &[&str]) -> Result<Options, String> {
        match parse(args.iter().map(|arg| arg.to_string()))? {
            Action::Run(options) => Ok(options),
            other => Err(format!("{other:?}")),
        }
    }

    #[test]
    fn reads_options_in_any_order() {
        let options = run(&["--min-score=80", "main..HEAD", "-n", "20", "--json"]).unwrap();
        assert_eq!(options.min_score, Some(80));
        assert_eq!(options.limit, Some(20));
        assert!(options.json);
        assert_eq!(options.source, Source::History(Some("main..HEAD".into())));
    }

    #[test]
    fn rejects_bad_input() {
        for args in [
            &["--min-score", "101"][..],
            &["--min-score"],
            &["--limit", "many"],
            &["--limit", "-1"],
            &["--json=yes"],
            &["--nope"],
            &["main", "dev"],
            &["main", "--message", "Add login"],
        ] {
            assert!(run(args).is_err(), "{args:?}");
        }
    }
}
