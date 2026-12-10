# AnomalyTrader

AnomalyTrader is an open-source trading research platform built with Laravel Rust, Inertia, Svelte 5, TypeScript, and Tailwind CSS. Local development uses SQLite.

## Before making changes

1. Write a specification for the GitHub issue. Include the goal, scope, constraints, acceptance criteria, and verification plan.
2. Share the specification and proposed GitHub actions with Ricardo. Wait for his approval before editing files or publishing anything on GitHub. An approved plan covers the steps named in it. Discuss scope changes before acting on them.
3. Work on one issue at a time. Before editing code, use a dedicated Git worktree for that issue on an issue branch from the current `main`. Follow [CONTRIBUTING.md](CONTRIBUTING.md) for worktree isolation, branch names, commit messages, and issue links. Leave Ricardo’s VS Code checkout, its checked-out branch, and his running app untouched. If you need to run the app locally, use separate ports and a separate SQLite database.

## Carry the issue through to a passing pull request

1. Implement the approved scope and verify each acceptance criterion. Run the relevant local checks and review the staged diff before committing or pushing.
2. Open a pull request linked to the issue. Describe what changed, what you verified, and any remaining limitations.
3. Follow GitHub Actions until all required checks pass for the latest commit. Investigate failures, fix what is within scope, and rerun the checks. Opening the pull request or pushing a fix is an intermediate step.
4. If progress requires Ricardo’s approval, access you lack, or a change outside the approved scope, report the specific blocker and the checks still pending. Continue any independent work you can complete.
5. Report the pull request link and its verified check results. Ricardo reviews the pull request and decides when to merge.

## Protect the repository and its data

- Treat `AGENTS.md`, `CLAUDE.md`, `.agents/`, `.githooks/`, and `.github/workflows/` as guardrail files. Changes require a separate owner approval for the exact PR head commit, following the procedure in [CONTRIBUTING.md](CONTRIBUTING.md). Ricardo posts the approval himself.
- Keep credentials, local environment files, private logs, and data without redistribution rights out of Git and public GitHub content.
- Use historical or simulated data for initial research. Record the data source, research period, and assumptions so experiments can be reproduced.
- Get separate approval before implementing live trading, broker integrations, deployments, or changes to repository settings.

## Project layout

- `src/app.rs` configures the Laravel application, migrations, authentication, routes, and middleware.
- `src/routes/` defines web, API, and channel routes.
- `src/http/handlers/` contains request handlers organized by resource.
- `src/http/middleware/` contains application middleware, including `HandleInertiaRequests`.
- `src/models/` contains database models and factories.
- `src/config/` contains application configuration.
- `src/console/`, `src/events/`, and `src/listeners/` contain console commands, events, and listeners.
- `database/migrations/` contains database migrations.
- `resources/js/pages/` contains Inertia pages written as Svelte components.
- `tests/` contains Laravel Rust tests using `#[laravel::test]`.

## Development commands

| Task | Command |
| --- | --- |
| Start the local development stack | `npm run dev` |
| Run Rust tests | `cargo test --locked --all-targets` |
| Check Rust formatting | `cargo fmt --check` |
| Format Rust code | `cargo fmt` |
| Lint Rust | `cargo clippy --locked --all-targets -- -D warnings` |
| Type-check Svelte | `npm run types:check` |
| Check frontend lint and formatting | `npm run check` |
| Build frontend assets | `npm run build` |
| Build assets with server-side rendering | `npm run build:ssr` |
| Run a Laravel command | `laravel <command>` or `cargo run -- <command>` |

Use the local setup in [README.md](README.md). For a focused Rust test, pass its name to `cargo test`, for example `cargo test --locked posts`.

## Laravel Rust conventions

- Read the documentation for the installed `laravel-rust` version before choosing a framework API. The `writing-laravel-rust-apps` skill explains how to locate those docs.
- Follow existing patterns in neighboring files. Organize files by domain. Keep a model’s factory and policy with its model, and group related events or listeners where that keeps the code easier to follow.
- Keep request handlers small and resource-oriented. Use standard CRUD actions such as `index`, `show`, `create`, `store`, `edit`, `update`, and `destroy`. Give operations that do not fit those actions a focused sub-resource handler.
- Write direct, idiomatic Rust with descriptive domain names and small functions. Introduce abstractions when the code needs them. Use comments to explain decisions the code cannot make obvious.
- Test application behavior. Use Laravel Rust HTTP feature tests and subsystem fakes such as `queue::fake` and `mail::fake`. Test jobs, listeners, and scheduled logic directly when that gives clearer coverage.

## Laravel Rust skills

Read the relevant skill in `.agents/skills/` before working in these areas:

- `writing-laravel-rust-apps` for version-matched documentation, application structure, handlers, and Rust conventions.
- `database-and-models` for models, typed queries, relationships, migrations, schema changes, and factories.
- `validation-and-input` for typed request bodies, query parameters, authorization hooks, and custom validation.
- `auth-and-authorization` for session and request authentication, auth pages, policies, and permission checks.
- `queues-and-workflows` for queued jobs, durable workflows, events, listeners, and scheduled tasks.
- `testing-laravel-rust-apps` for feature tests, database fixtures, fakes, and direct tests of background work.
- `inertia-frontend` for Inertia 3 with Svelte 5, TypeScript, forms, shared props, and Vite Plus.
- `upgrading-laravel-rust` for framework upgrades and the installed version’s upgrade notes.
