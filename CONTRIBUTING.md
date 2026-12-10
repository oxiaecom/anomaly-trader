# Contributing to AnomalyTrader

Open or pick a GitHub issue before starting a change. Agree on the scope and acceptance criteria in the issue. Keep each branch and pull request focused on one issue.

## Development agent worktrees

Before editing code, use a dedicated Git worktree for the issue with an issue branch based on current `main`. Reuse the worktree if the session is already in the dedicated worktree for that issue. Verify the checkout and branch with `git worktree list` and `git status --short --branch`.

Do not edit files or switch branches in Ricardo’s VS Code checkout, or stop or restart his running app. If local verification needs an app instance, run it from the issue worktree with separate ports and a separate SQLite database.

## Branches and commits

- Branch from `main`. Use `<type>/<issue>-<short-name>`, for example `chore/2-install-laravel-rust-svelte`. Use lowercase letters, digits and hyphens in the short name.
- Use a [Conventional Commit](https://www.conventionalcommits.org/en/v1.0.0/) for each commit subject and the pull request title. Use `type(scope): description` with an optional scope in lowercase and a short English description. For example, `chore(setup): scaffold Laravel Rust and Svelte 5`.
- Valid types are `feat`, `fix`, `docs`, `chore`, `test`, `refactor`, `perf`, `build`, `ci`, `style` and `revert`. Rebase your branch to pick up changes from `main`.

### Local Git hooks

From a trusted checkout of `main`, run `sh .githooks/install` once per clone and again when the hooks change. The installer copies the reviewed scripts into Git's local hooks directory. Switching branches leaves those installed copies in place. The hooks run offline and reject an invalid branch name or commit subject before a commit is created.

## Pull requests

Link the issue with `Closes #<issue>` in the pull request body. Include what changed and which checks you ran. GitHub verifies the branch, linked issue, title and commit subjects before a pull request can be squash-merged. A maintainer reviews the change and decides when to merge.

Changes to `AGENTS.md`, `CLAUDE.md`, `.agents/`, `.githooks/`, or `.github/workflows/` require the repository owner's approval of the current head commit. After reviewing the changes, the owner posts a standalone pull request comment in the form `Approve guardrail changes: <full commit SHA>` and reruns the **Contribution policy** workflow. A new head commit requires a new approval.

## Rust tests

- A feature that adds or changes Rust behavior must test the new behavior and its relevant error cases.
- A Rust bug fix must include a regression test that fails against the old implementation and passes with the fix. Record the test command and both results in the pull request.

The required **Issue, branch and commits** status checks Rust source changes regardless of PR title or branch type. It accepts a new or changed body of a function marked `#[test]`, `#[laravel::test]`, or `#[tokio::test]` (including attribute arguments), under `tests/` or inline. Formatting, comments, renames, moves, and test deletions alone do not count as test coverage. Reviewers still verify that the tests cover the behavior and that regression evidence is valid.

If a test is not appropriate, add a line beginning `Rust test exception reason:` followed by a specific explanation to the PR description. The repository owner must post a standalone comment `Approve Rust test exception: <full commit SHA>` and rerun **Contribution policy**. This approval applies only to that PR head and is separate from guardrail approval.

## Research

Record the data source, research period and assumptions for each experiment. Use historical or simulated data for initial work. Discuss live trading or broker integration in a dedicated issue before implementation. Keep credentials, local environment files and data without redistribution rights out of the repository.
