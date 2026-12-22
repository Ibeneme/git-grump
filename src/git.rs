//! Reads commits by running the `git` command. Nothing leaves your machine.

use std::path::Path;
use std::process::Command;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Commit {
    pub id: String,
    pub is_root: bool,
    pub message: String,
}

/// Returns commits from newest to oldest. Merge commits are skipped.
pub fn log(
    path: &Path,
    revision: Option<&str>,
    limit: Option<usize>,
) -> Result<Vec<Commit>, String> {
    let mut command = Command::new("git");
    command
        .arg("-C")
        .arg(path)
        .args(["-c", "log.showSignature=false", "log", "-z", "--no-merges"])
        .args(["--no-color", "--encoding=UTF-8", "--format=%H%n%P%n%B"]);
    if let Some(limit) = limit {
        command.arg(format!("--max-count={limit}"));
    }
    // Stops a revision that starts with a dash from being read as an option.
    command.args(["--end-of-options", revision.unwrap_or("HEAD"), "--"]);

    let output = command
        .output()
        .map_err(|error| format!("could not run git: {error}"))?;
    if !output.status.success() {
        let reason = String::from_utf8_lossy(&output.stderr);
        return Err(reason.trim().trim_start_matches("fatal: ").to_string());
    }
    Ok(parse(&String::from_utf8_lossy(&output.stdout)))
}

fn parse(output: &str) -> Vec<Commit> {
    output
        .split('\0')
        .filter_map(|record| {
            let mut parts = record.splitn(3, '\n');
            let id = parts.next()?.trim();
            let parents = parts.next()?;
            let message = parts.next().unwrap_or("");
            (!id.is_empty()).then(|| Commit {
                id: id.to_string(),
                is_root: parents.trim().is_empty(),
                message: message.trim_end().to_string(),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_records() {
        let commits = parse("aaa\nbbb\nSubject\n\nBody\n\0bbb\n\nFirst\n\0ccc\nbbb\n");
        assert_eq!(commits.len(), 3);
        assert_eq!(commits[0].message, "Subject\n\nBody");
        assert!(!commits[0].is_root);
        assert!(commits[1].is_root);
        assert_eq!(commits[2].message, "");
        assert!(parse("").is_empty());
    }
}
