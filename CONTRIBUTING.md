# Contributing to AnomalyTrader

Open or pick a GitHub issue before starting a change. Agree on the scope and acceptance criteria in the issue. Keep each branch and pull request focused on one issue.

## Branches and commits

- Branch from `main`. Use `<type>/<issue>-<short-name>`, for example `chore/2-install-laravel-rust-svelte`. Use lowercase letters, digits and hyphens in the short name.
- Use a [Conventional Commit](https://www.conventionalcommits.org/en/v1.0.0/) for each commit subject and the pull request title. Use `type(scope): description` with an optional scope in lowercase and a short English description. For example, `chore(setup): scaffold Laravel Rust and Svelte 5`.
- Valid types are `feat`, `fix`, `docs`, `chore`, `test`, `refactor`, `perf`, `build`, `ci`, `style` and `revert`. Rebase your branch to pick up changes from `main`.

### Local Git hooks

From a trusted checkout of `main`, run `sh .githooks/install` once per clone and again when the hooks change. The installer copies the reviewed scripts into Git's local hooks directory. Switching branches leaves those installed copies in place. The hooks run offline and reject an invalid branch name or commit subject before a commit is created.

## Pull requests

Link the issue with `Closes #<issue>` in the pull request body. Include what changed and which checks you ran. GitHub verifies the branch, linked issue, title and commit subjects before a pull request can be squash-merged. A maintainer reviews the change and decides when to merge.

Changes to `AGENTS.md`, `CLAUDE.md`, `.agents/`, `.githooks/`, or `.github/workflows/` require the repository owner's approval of the current head commit. After reviewing the changes, the owner posts a standalone pull request comment in the form `Approve guardrail changes: <full commit SHA>` and reruns the **Contribution policy** workflow. A new head commit requires a new approval.

## Research

Record the data source, research period and assumptions for each experiment. Use historical or simulated data for initial work. Discuss live trading or broker integration in a dedicated issue before implementation. Keep credentials, local environment files and data without redistribution rights out of the repository.
