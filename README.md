# git-grump

**Grades your git commit messages, and grumbles about the bad ones.**

[![CI](https://github.com/Ibeneme/git-grump/actions/workflows/ci.yml/badge.svg)](https://github.com/Ibeneme/git-grump/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

```console
$ git grump
  44/100  grade D   10 commits, 6 with problems

  "50% of these say something changed. Thank you. So does the commit existing."

  Problems
       5  vague            say what changed, not just that something did
       1  unfinished       squash WIP and fixup commits before sharing them
       5  too-short        use at least 10 characters
       2  repeated         an earlier commit already has this message

  Worst commits
  46bc4c47  updates  (vague, too-short, repeated)
  80bf9769  updates  (vague, too-short, repeated)
  33f8eff9  fix  (vague, too-short)
  64ebcff9  updates  (vague, too-short)
  0ea32764  wip cart  (unfinished, too-short)
  ...and 1 more. Use --all to see them.
```

- **Private:** it only reads your local history. Nothing is uploaded.
- **Small:** one program, no dependencies beyond git itself.
- **Useful in CI:** set a minimum score and fail the build below it.

## Install

You need [Rust](https://rustup.rs) 1.85 or newer, and git.

```sh
cargo install --git https://github.com/Ibeneme/git-grump
```

Git picks it up as a command, so you can run `git grump` in any repository. For help, use `git grump -h`.

## Usage

```sh
git grump                          # grade the current branch
git grump main..HEAD               # only the commits on this branch
git grump -n 20                    # only the newest 20
git grump --all                    # list every problem commit
git grump --min-score 75           # exit with code 1 below 75
git grump --json                   # for scripts
git grump --polite                 # the facts, without the attitude
git grump --message "fix bug"      # check one message
```

### Stop bad messages before they happen

Save this as `.git/hooks/commit-msg` and run `chmod +x .git/hooks/commit-msg`:

```sh
#!/bin/sh
git grump --file "$1"
```

### Check pull requests with GitHub Actions

```yaml
name: Commit messages
on: pull_request
jobs:
  grump:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
        with:
          fetch-depth: 0
      - run: cargo install --git https://github.com/Ibeneme/git-grump
      - run: git grump "origin/${{ github.base_ref }}..HEAD" --min-score 75
```

## How scoring works

Every commit starts at 100 and loses points for each problem, down to 0. The final score is the average, rounded down.

| Problem | Points | Example |
|---|---|---|
| `empty` | -100 | No message at all |
| `vague` | -70 | `updates`, `fix bug`, `final changes` |
| `unfinished` | -50 | `wip cart`, `fixup! Add search` |
| `too-short` | -40 | Under 10 characters |
| `repeated` | -40 | An earlier commit has the same first line |
| `too-long` | -15 | First line over 72 characters |
| `no-blank-line` | -10 | Body starts right under the first line |
| `trailing-period` | -5 | `Add search.` |

**Grades:** A is 90 or more, B is 75, C is 60, D is 40, and anything lower is F.

Merge commits are skipped, version numbers like `v1.2.3` are fine, and the very first commit can be called whatever you like. [Conventional Commits](https://www.conventionalcommits.org) prefixes are understood, so `fix: updates` is still vague.

The list of vague words is English only. The other checks work in any language.

## Exit codes

| Code | Meaning |
|---|---|
| 0 | Fine |
| 1 | Score below the minimum |
| 2 | Something went wrong, such as not being in a git repository |

## Related tools

- [envowed](https://github.com/Ibeneme/envowed) finds undocumented environment variables
- [casetrap](https://github.com/Ibeneme/casetrap) finds file name case mistakes that break on Linux
- [git-stray](https://github.com/Ibeneme/git-stray) finds work that exists only on your computer
- [git-heavy](https://github.com/Ibeneme/git-heavy) finds what makes a repository big
- [localegap](https://github.com/Ibeneme/localegap) finds missing translations
- [mdsnag](https://github.com/Ibeneme/mdsnag) finds broken links in Markdown

## Contributing

Bug reports, new rules and better grumbles are welcome. Before opening a pull request, run:

```sh
cargo fmt && cargo clippy --all-targets -- -D warnings && cargo test
```

Jokes should pick on the message, never on the person who wrote it.

## License

[MIT](LICENSE)
