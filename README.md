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

## Desktop development (Tauri)

From the repository root, build the existing Rust CLI and migrate a **separate**
SQLite database. On macOS, install the Xcode command-line tools. Use the same
Rust and Node versions as for web development and install the SQLite CLI for the
offline fixture.

```sh
cargo build --locked --target-dir target
APP_ENV=local DB_CONNECTION=sqlite DATABASE_URL='sqlite://storage/app/desktop.sqlite?mode=rwc' \
  ./target/debug/anomaly-trader migrate
```

Load this synthetic five-minute candle once into a fresh desktop database. It
covers contract 19 at 14:00 UTC on 9 December 2026 and is not market data.

```sh
sqlite3 -bail storage/app/desktop.sqlite < tests/fixtures/desktop/candles.sql
npm ci --prefix desktop
npm run dev --prefix desktop
```

Click **Read candles**. The fixed sample query covers 14:00–15:00 UTC; the
fixture returns one row with a close of `125.75`. Skip the fixture to test an
empty database. For real data instead, run the historical import below with
the desktop database URL and use `--instrument 19`.

The shell embeds the Svelte build, so it opens no development or backend
ports. Each read starts the worktree's existing CLI executable directly,
runs only `research:read-candles` with fixed arguments, and collects its
JSON lines. The CLI opens `storage/app/desktop.sqlite` read-only. It exits after
each read; closing the window or quitting cancels and waits for an active
read before the desktop app exits. The database remains on disk. The web
server, queue worker, and regular CLI commands do not depend on the desktop
app, and their database is unchanged.

This is a development shell, not a packaged application. Rebuild the CLI
after backend changes, and rerun the desktop command after frontend changes.
The desktop checks are `npm run check --prefix desktop` and, after building
the frontend, `cargo test --locked --manifest-path desktop/src-tauri/Cargo.toml`.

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

### Research news feeds

The [starter catalogue](src/services/news/catalogue.json) contains 100 public
RSS and Atom endpoints. Multiple feeds from one publisher are separate sources;
topic feeds can overlap. Run the verifier to see which endpoints are usable
from your network and the date range and timestamp precision actually observed:

```sh
cargo run -- research:import-news --verify
cargo run -- research:import-news --verify --from 2024-01-02 --through 2024-01-04
```

To build a dataset outside Git, use a fresh SQLite database and run migrations.
For example, from a configured checkout:

```sh
news_dir="$(mktemp -d)"
export DATABASE_URL="sqlite://${news_dir}/news.sqlite?mode=rwc"
cargo run -- migrate
cargo run -- research:import-news --source techcrunch --from 2024-01-02 --through 2024-01-04
cargo run -- research:import-news --source techcrunch
```

Omit `--source` to import the whole catalogue. Dates are inclusive UTC days;
a date-range import skips sources without a supported archive, rather than
presenting recent feed entries as historical coverage. A nonzero exit status
reports one or more source failures; successful sources and pages stay stored.
Retry a failed source with `--source` and repeat the original date options if
applicable. Use `--catalogue path/to/catalogue.json` to use your own source keys,
publisher names and official HTTPS feed URLs. An optional `wordpress_archive`
points to the publisher's WordPress posts API endpoint. Keep the source keys
stable between imports.

Records in `source_records` are independent of research events. The first
retrieval timestamp and acquisition method (`live` or `archive`) are retained
when the source key and entry ID or normalized URL match. URL matching ignores
fragments and known tracking parameters (including `utm_*`); other query
parameters and the original article reference are retained. A later import
can fill in missing publication metadata or upgrade a date-only value to a
timestamp without changing when or how the item first arrived. `published_at` is
only set when a publication instant is known. Date-only values are stored in
`publication_date`; a missing publication date stays null. Atom's update
timestamp is not a publication timestamp. The importer does not store article
bodies or summaries; a public feed URL does not grant redistribution rights.
A successful archive request shows what the endpoint returned for that
window, not that its historical index is complete or that items were available
to the researcher at their publication time.

Verification on 2026-12-10: 100 of 100 live feeds returned usable entries.
The initial archive run for 2024-01-02 through 2024-01-04 UTC observed:

| Source | Observed dates (UTC) | Records | Publication precision |
| --- | --- | ---: | --- |
| NASA | 2024-01-03 to 2024-01-04 | 18 | 18 with timestamps |
| TechCrunch | 2024-01-02 to 2024-01-04 | 65 | 65 with timestamps |

The other 98 feeds have no configured archive route; historical coverage for
them was not verified.
