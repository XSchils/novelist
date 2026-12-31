# Novelist

A distraction-free Rust writing app for Windows. Read `docs/design.md` before
any work: it holds the decisions and the reasons for them.

## Where the work is

- Tasks live only in the GitHub issues and milestones of
  https://github.com/XSchils/novelist. Don't copy them into files here.
- Next task: the lowest-numbered open issue in the earliest open milestone
  (`gh issue list -R XSchils/novelist --milestone "<name>"`). Read its
  comments first.
- Write progress, decisions and blockers back as comments on the issue. Close
  the issue through the PR (`Closes #N`).
- If a decision changes, update `docs/design.md` in the same PR.
- This project does not use Linear or Greptile.

## Rules

- Commit as `projects@xanderschils.com` (check `git config user.email`).
  Commit messages are one sentence, with no Claude attribution anywhere.
- Work on a branch and open a PR against `main`. CI must pass before merge.
- Tests go in a `tests/` folder next to `src/`, never in `src/`.
- Code the phone or the server needs too goes in `core/`, which has no
  dependencies. Read `docs/phone.md` for either of them.
- Add a CHANGELOG.md entry for every user-facing change.
