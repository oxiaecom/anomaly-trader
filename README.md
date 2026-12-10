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

To collect periodically, use the same migrated SQLite database and start the
collector in a separate terminal:

```sh
cargo run -- research:collect-news --interval 300 --source techcrunch
```

Omit `--source` to poll the whole catalogue, repeat it to select multiple keys,
or pass `--catalogue` to use a custom catalogue. The first round starts
immediately. Each round finishes before the next wait starts (300 seconds by
default), so slow feeds do not cause overlapping rounds. The collector prints
success or failure and the count of new records for each source, then retries
failed sources in the next round without skipping the others.

Stop the collector with Ctrl+C. The collector process, not the Tauri window,
must stay running: closing the window does not stop a collector started in
its own terminal. Closing that terminal or stopping the process stops polling;
missed polls are not replayed. Restart with the same `DATABASE_URL` and source
keys to keep the stored records and their original receipt times. Run only one
collector for a given set of feeds and database; separate processes do not
coordinate their polling.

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
