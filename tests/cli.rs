//! Runs the real program against real, temporary git repositories.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU32, Ordering};

struct Repo(PathBuf);

impl Repo {
    fn new() -> Repo {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("git-grump-{}-{number}", std::process::id()));
        fs::create_dir_all(&path).unwrap();
        let repo = Repo(path);
        repo.git(&["init", "--quiet", "--initial-branch=main"]);
        repo
    }

    fn with(messages: &[&str]) -> Repo {
        let repo = Repo::new();
        for message in messages {
            repo.commit(message);
        }
        repo
    }

    fn git(&self, args: &[&str]) {
        let output = Command::new("git")
            .arg("-C")
            .arg(&self.0)
            .args(["-c", "user.name=Test", "-c", "user.email=test@example.com"])
            .args([
                "-c",
                "commit.gpgsign=false",
                "-c",
                "core.hooksPath=/dev/null",
            ])
            .args(args)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }

    fn commit(&self, message: &str) {
        self.git(&[
            "commit",
            "--quiet",
            "--allow-empty",
            "--allow-empty-message",
            "-m",
            message,
        ]);
    }

    fn grump(&self, args: &[&str]) -> Output {
        grump_in(&self.0, args)
    }
}

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn grump_in(path: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_git-grump"))
        .current_dir(path)
        .args(args)
        .output()
        .unwrap()
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

#[test]
fn grades_a_messy_history() {
    let repo = Repo::with(&["first commit", "Add login page", "updates", "updates", ""]);
    let output = repo.grump(&["--json"]);
    assert_eq!(output.status.code(), Some(0));
    let json = stdout(&output);
    // 100 + 100 + 0 + 0 + 0 over five commits. "updates" loses 110, floored at 0.
    assert!(
        json.starts_with("{\"score\":40,\"grade\":\"D\",\"commits\":5,\"flagged\":3,"),
        "{json}"
    );
    assert!(
        json.contains("\"empty\":1") && json.contains("\"repeated\":1"),
        "{json}"
    );
}

#[test]
fn minimum_score_sets_the_exit_code() {
    let repo = Repo::with(&["first commit", "updates"]);
    assert_eq!(repo.grump(&["--min-score", "50"]).status.code(), Some(0));
    assert_eq!(repo.grump(&["--min-score", "51"]).status.code(), Some(1));
}

#[test]
fn a_range_only_grades_new_commits() {
    let repo = Repo::with(&["first commit", "updates"]);
    repo.git(&["switch", "--quiet", "--create", "feature"]);
    repo.commit("Add search to the product list");
    let output = repo.grump(&["main..feature", "--min-score", "100"]);
    assert_eq!(output.status.code(), Some(0), "{}", stdout(&output));
    assert_eq!(
        repo.grump(&["main..main", "--min-score", "100"])
            .status
            .code(),
        Some(0)
    );
}

#[test]
fn merge_commits_are_ignored() {
    let repo = Repo::with(&["first commit"]);
    repo.git(&["switch", "--quiet", "--create", "feature"]);
    repo.commit("Add search to the product list");
    repo.git(&["switch", "--quiet", "main"]);
    repo.git(&["merge", "--quiet", "--no-ff", "-m", "x", "feature"]);
    assert!(stdout(&repo.grump(&["--json"])).contains("\"commits\":2,\"flagged\":0"));
}

#[test]
fn problems_are_reported_not_crashed_on() {
    let empty = Repo::new();
    assert_eq!(empty.grump(&[]).status.code(), Some(2));

    let repo = Repo::with(&["first commit"]);
    assert_eq!(repo.grump(&["no-such-branch"]).status.code(), Some(2));
    assert_eq!(
        repo.grump(&["--repo", "/no/such/folder"]).status.code(),
        Some(2)
    );
    assert_eq!(repo.grump(&["--wat"]).status.code(), Some(2));
}

#[test]
fn works_as_a_commit_msg_hook() {
    let repo = Repo::with(&["first commit"]);
    let file = repo.0.join("MSG");
    let check = |text: &str| {
        fs::write(&file, text).unwrap();
        repo.grump(&["--file", "MSG"]).status.code()
    };
    assert_eq!(
        check("Add login page\n\n# Please enter a message\n"),
        Some(0)
    );
    assert_eq!(check("updates\n"), Some(1));
    assert_eq!(check("# only comments\n"), Some(1));
    assert_eq!(check("Merge branch 'main'\n"), Some(0));
    assert_eq!(check("fixup! Add login page\n"), Some(0));
    assert_eq!(
        check("Add login page\n# ------------------------ >8 ------------------------\ndiff\n"),
        Some(0)
    );
}

#[test]
fn a_real_hook_blocks_a_bad_commit() {
    let repo = Repo::with(&["first commit"]);
    let hook = repo.0.join(".git/hooks/commit-msg");
    fs::create_dir_all(hook.parent().unwrap()).unwrap();
    let program = env!("CARGO_BIN_EXE_git-grump");
    fs::write(&hook, format!("#!/bin/sh\n\"{program}\" --file \"$1\"\n")).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&hook, fs::Permissions::from_mode(0o755)).unwrap();
    }
    let commit = |message: &str| {
        Command::new("git")
            .arg("-C")
            .arg(&repo.0)
            .args(["-c", "user.name=Test", "-c", "user.email=test@example.com"])
            .args([
                "-c",
                "commit.gpgsign=false",
                "-c",
                "core.hooksPath=.git/hooks",
            ])
            .args(["commit", "--quiet", "--allow-empty", "-m", message])
            .output()
            .unwrap()
            .status
            .success()
    };
    assert!(!commit("updates"));
    assert!(commit("Add login page"));
}
