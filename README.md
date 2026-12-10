# AnomalyTrader

Open-source trading research platform for exploring market anomalies and testing trading hypotheses.

AnomalyTrader starts with Laravel Rust, Svelte 5, TypeScript and Inertia. The local setup uses SQLite.

## Local setup

Install Rust with rustup and Node.js 24.11 or newer in the Node 24 LTS line. Rustup selects the compiler version from `rust-toolchain.toml`.

```sh
cp .env.example .env
npm ci
cargo run -- key:generate
cargo run -- migrate
npm run dev
```

Open [localhost:8000](http://localhost:8000).

## Historical research pilot

After migrating the database, import public Polymarket Perps trade candles and read them as newline-delimited JSON:

```sh
cargo run -- research:import-candles 2026-12-09T14:00:00Z 2026-12-09T15:00:00Z
cargo run -- research:read-candles 19 2026-12-09T14:00:00Z 2026-12-09T15:00:00Z
```

Use five-minute boundaries with an inclusive start and an exclusive end. Candle starts are stored as Unix milliseconds (UTC); decimal values remain strings. Windows without trades are not filled. Failed requests identify the affected contract and range; use `--instrument <id>` with the import command to retry only that contract. Previously saved windows remain available.

Source records can be created before an event exists. Both creation commands print the new ID. Pass those IDs to the link command; repeat it with a different source record to attach more sources.

```sh
cargo run -- research:add-source "Example publisher" "https://example.org/decision" --published-at 2026-01-28T19:01:00Z
cargo run -- research:add-event "Example rate decision" --occurred-at 2026-01-28T19:00:00Z
cargo run -- research:link-source <event-id> <source-record-id>
```

## Checks

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked --all-targets
npm run types:check
npm run check
npm run build
```

See [CONTRIBUTING.md](CONTRIBUTING.md) for the issue and pull request workflow. The Laravel starter includes its [MIT license notice](LICENSE.md).
