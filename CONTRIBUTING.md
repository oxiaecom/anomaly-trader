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

### What authors report

Include these sections in every PR description. Replace the prompts with facts, report only outcomes you observed, and keep private information and raw logs out of public descriptions.

```markdown
### AI contribution

- AI: [Not used, or describe what AI did, such as drafting code or writing tests.]
- Maintainer decisions: [Substantive scope or design decisions, or none to report.]

### Verification

- Local commands: [Exact commands and outcomes, or not run and why.]
- Manual checks: [What you checked and the outcome, or not run and why.]
- GitHub checks: [Names and outcomes on the PR head, or pending.]
- Unverified acceptance criteria: [Which criteria and why, or none.]
```

### What reviewers verify

Record the latest PR head commit SHA. Check the diff and relevant tests against the linked issue, agreed scope, and each acceptance criterion. Distinguish what the author reported, what you verified independently, and what GitHub checks reported for that commit.

For each actionable finding, give the file and line, the scenario that exposes the problem, its impact, and the expected behavior. After fixes, recheck the findings and required GitHub checks on the new head. Note anything you could not verify.

End with one outcome: **ready for merge**, **changes needed**, or **verification blocked**. Explain any remaining changes or blockers. The maintainer decides when to merge.

## Rust tests

- A feature that adds or changes Rust behavior must test the new behavior and its relevant error cases.
- A Rust bug fix must include a regression test that fails against the old implementation and passes with the fix. Record the test command and both results in the pull request.

The required **Issue, branch and commits** status checks Rust source changes regardless of PR title or branch type. It accepts a new or changed body of a function marked `#[test]`, `#[laravel::test]`, or `#[tokio::test]` (including attribute arguments), under `tests/` or inline. Formatting, comments, renames, moves, and test deletions alone do not count as test coverage. Reviewers still verify that the tests cover the behavior and that regression evidence is valid.

If a test is not appropriate, add a line beginning `Rust test exception reason:` followed by a specific explanation to the PR description. The repository owner must post a standalone comment `Approve Rust test exception: <full commit SHA>` and rerun **Contribution policy**. This approval applies only to that PR head and is separate from guardrail approval.

## Project structure

Follow the existing Laravel Rust and Inertia conventions at framework entry points. Keep routes, handlers, commands, and migrations in their established directories even when they belong to the same feature.

| What you are adding | Where it belongs |
| --- | --- |
| Application logic or an external data adapter | `src/services/`. Keep reusable logic here rather than in HTTP handlers or commands. See `src/services/polymarket.rs` for an existing adapter. |
| Persistent model | `src/models/`. Keep its factory and policy with the model. |
| HTTP endpoint | Declare the route in the appropriate module under `src/routes/`; put request handling in `src/http/handlers/`. |
| CLI entry point | `src/console/`. Follow the registration pattern in `src/console/mod.rs` and delegate reusable work to a service. |
| Database migration | Add a timestamped migration under `database/migrations/` and follow the existing registration in `src/app.rs`. |
| Svelte page or component | Put Inertia pages in `resources/js/pages/`. Colocate a page-specific component with its page; use `resources/js/components/` when a component is shared across pages. |
| Test or fixture | Put HTTP feature and service integration tests under `tests/` (see `tests/research.rs`); small unit tests can live beside the Rust code. Use `tests/fixtures/<feature>/` for small, deterministic inputs that can be redistributed. |
| Documentation | Keep setup and usage in [README.md](README.md) and contribution conventions here. Use `docs/` if a topic needs a standalone guide, and link to it from the README. |

Start with one clearly named module per responsibility. For example, a new news-feed adapter can live in `src/services/news_feed.rs`, with parsing and error cases in `tests/news_feed.rs` and a synthetic feed sample in `tests/fixtures/news_feed/`. A historical backtest can start in `src/services/backtest.rs`, with deterministic cases in `tests/backtest.rs` and a CLI entry point in `src/console/research_backtest.rs`. These paths are examples for new code, not existing modules. When a feature has several related files that change together (for example, multiple feed adapters and a shared parser), group them in a domain subdirectory such as `src/services/news/` rather than adding layers to a single-file feature.

Commit source, migrations, documentation, and permitted test fixtures. Keep downloaded datasets, generated research results, caches, model outputs, and local research databases under the ignored `storage/app/` directory (for example, `storage/app/research/`) or in storage outside the checkout. Record how to reproduce results instead of committing those artifacts.

## Research

Record the data source, research period and assumptions for each experiment. Use historical or simulated data for initial work. Discuss live trading or broker integration in a dedicated issue before implementation. Keep credentials, local environment files and data without redistribution rights out of the repository.
